//! コマンドカタログ（core/help/help/command_catalog.py）に合わせる、人が決める情報。
//!
//! コマンドを追加したら、COMMAND_META に "/名前"（スラッシュ）か "!名前"（プレフィックス）の
//! キーで 1 行足してください。足し忘れると tests/test_command_catalog.py が知らせます。
//!
//! 各項目で使えるキー（category 以外は省略できる）
//! - category: CATEGORIES の id
//! - summary: 一覧に出す 1 行の説明（コマンドの description が空・分かりにくいときに上書き）
//! - usage: 使い方の例（省略すると引数から自動で作る）
//! - options: {"引数名": "説明"}（プレフィックスコマンドの引数には説明が付いていないので、ここで補う）
//! - permissions: 自動で読み取れない権限（コマンドの中で確かめている場合など）
//! - hidden: True にすると /help や Web の一覧に出さない（デバッグ用・持ち主専用など）
//! - guide: 詳しい説明（Markdown）
//! - guide_key: core/game/hub/game_guides.py の GAME_GUIDES のキー。そのゲームのルール説明を guide として使う

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
    }
}
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}
#[derive(Debug, Clone)]
struct __XlateExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateExc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.msg)
    }
}
fn __xlate_install_exc_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(std::boxed::Box::new(move |info| {
            if info.payload().is::<__XlateExc>() {
                return;
            }
            prev(info);
        }));
    });
}
fn __xlate_raise(kind: &str, msg: String) -> ! {
    __xlate_install_exc_hook();
    std::panic::panic_any(__XlateExc {
        kind: kind.to_string(),
        msg,
    })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => {
            Some("UnicodeError")
        }
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded"
        | "LoginFailure"
        | "ConnectionClosed"
        | "PrivilegedIntentsRequired"
        | "InvalidData" => Some("ClientException"),
        "ExtensionFailed"
        | "ExtensionNotFound"
        | "NoEntryPointError"
        | "ExtensionAlreadyLoaded"
        | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => {
            Some("ClientError")
        }
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError"
        | "ConnectionAbortedError"
        | "ConnectionRefusedError"
        | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning" | "Error" => {
            Some("Exception")
        }
        "EvalError" | "RangeError" | "URIError" => Some("Error"),
        "Exception" | "SystemExit" | "KeyboardInterrupt" | "GeneratorExit" => Some("BaseException"),
        _ => None,
    }
}
fn __xlate_exc_matches(exc: &__XlateExc, expected: &str) -> bool {
    if expected.is_empty() {
        return true;
    }
    expected.split('|').any(|target| {
        if target == "BaseException" || exc.kind.split('|').any(|k| k == target) {
            return true;
        }
        let target = target.rsplit('.').next().unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" {
                "OSError"
            } else {
                cur
            };
            if cur_norm == target_norm {
                return true;
            }
            match __xlate_exc_parent(cur) {
                Some(parent) => cur = parent,
                None => return false,
            }
        }
    })
}

// from __future__ import annotations (compile-time only)

pub fn __data_CATEGORIES() -> &'static Vec<Value> {
    static DATA: std::sync::OnceLock<Vec<Value>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| vec![serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("support")).unwrap()), (("label").to_string(), serde_json::to_value(&("サポート")).unwrap()), (("description").to_string(), serde_json::to_value(&("ヘルプ、サーバーをまたぐグローバルチャット、匿名のつぶやき、fujo statusなど、サーバー生活を便利にする機能です。")).unwrap()), (("guide").to_string(), serde_json::to_value(&("## はじめに\n`/help` でカテゴリごとのコマンド一覧を見られます。`/help command:` にコマンド名を入れると、そのコマンドの使い方だけを表示します。\n\n## グローバルチャット\nつないだチャンネルの発言が、ほかのサーバーの接続先へ届きます。チャンネルの接続・解除と荒らし対策（NG ワード・ブロック）は `/support` の「グローバルチャット」から設定します。通話のルームの作成・参加は `/vc` の「グローバルVCルーム」から行います。\n\n## 隠し機能: 今北産業\n会話の途中で「今北産業」と送ると、直近の会話を最大3行で要約します。")).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("economy")).unwrap()), (("label").to_string(), serde_json::to_value(&("コイン")).unwrap()), (("description").to_string(), serde_json::to_value(&("サーバー共通のコイン（AGO）を稼ぎ、使い、増やすための機能です。")).unwrap()), (("guide").to_string(), serde_json::to_value(&("## コインのしくみ\nはじめて `/general` の「プレイヤー状況」を使うと 10 AGO もらえます。残高の確認、ほかの人への送金、保有ランキングは、すべて `/general` の「マネー」から行います。\n\n## コインの使い道\n「マネー」では、アゴトークンを市場で売買したり、アイテムや宝箱の売買、工房での生産と合成ができます。採掘や宝くじで増やすこともできますが、宝くじは外れると賭けた分を失います。ほかの人から盗む機能もありますが、失敗すると罰金があるので注意してください。\n\n## 数字当て\n`/game` の「数字当て」は 1〜3 の数字を当てるゲームです。当たると賭け額の 2.8 倍がもらえ、外れると 1.5 倍が引かれます。負けても残高がマイナスにならない額までしか賭けられません。")).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("game")).unwrap()), (("label").to_string(), serde_json::to_value(&("パーティーゲーム")).unwrap()), (("description").to_string(), serde_json::to_value(&("人狼・ワードウルフ・UNO・ダウト・NGワード・お題しりとり・じゃんけん・Wordle・神経衰弱・ババ抜き・大富豪など、チャンネルのみんなで遊べるゲームです。")).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 遊び方\nそれぞれのゲームのコマンドを実行すると参加者の募集が始まり、ボタンで参加できます。ルールは各コマンドの「ガイド」で確認できます。\n\n## 人数の目安\n人狼は 5 人以上、ワードウルフとダウトは 3 人以上、UNO は 2 人以上で遊べます。")).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("voice")).unwrap()), (("label").to_string(), serde_json::to_value(&("ボイス・音楽")).unwrap()), (("description").to_string(), serde_json::to_value(&("ボイスチャンネルでの音楽再生と、録音・文字起こし・ボイスチェンジャー・他サーバーとの通話など、`/vc` の機能です。")).unwrap()), (("guide").to_string(), serde_json::to_value(&("## はじめに\n先に自分がボイスチャンネルに入ってから `/vc` を実行してください。音楽の再生は `/vc` の「音楽」にある音楽操作パネルから行い、URL・検索語・音声ファイルの再生、一時停止・キュー・音響設定・プレイリスト操作まで実行できます。パネルの自動再生を ON にすると、キューが尽きたときに VC にいる人のリクエスト履歴などから自動で曲を補充します。録音・やまびこ・文字起こし・カラオケ、ボイスチェンジャー、読み上げ、ランダム通話・グローバルVCも、すべて `/vc` のジャンルから選べます。\n\n## 注意\n音楽とボイスの機能は、どれも Bot の接続を 1 つ使います。ほかの機能が使用中のときは断られるので、`/vc` の「VC接続」にある「状態」で何が使っているかを確かめ、終わってから（または「退出」してから）実行してください。録音を始めると、チャンネルに「録音を開始しました」と表示されます。誰もいない状態が 3 分続くと Bot は自動で退出します。")).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("fun")).unwrap()), (("label").to_string(), serde_json::to_value(&("おたのしみ・AI")).unwrap()), (("description").to_string(), serde_json::to_value(&("画像生成、AI との会話、チャンネルの雰囲気分析、検索リンク、暗算・ダンジョンなどのひとりで遊べる機能です。")).unwrap()), (("guide").to_string(), serde_json::to_value(&(())).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("admin")).unwrap()), (("label").to_string(), serde_json::to_value(&("サーバー管理")).unwrap()), (("description").to_string(), serde_json::to_value(&("認証パネル、メッセージの一括削除、ミュートなど、管理者向けの機能です。多くは管理用の権限が必要です。")).unwrap()), (("guide").to_string(), serde_json::to_value(&("## はじめに\nサーバー設定ウィザード（`/setup`）は廃止されました。グローバルチャットの接続・解除と荒らし対策は `/support` の「グローバルチャット」から設定できます。認証等は、既存の設定がある場合に限り引き続き動作します。")).unwrap())].into_iter().collect())])
}

pub const OPTIONAL_COMMANDS: &[(&str, &str)] = &[
    (
        "/judge",
        "needle3 が入っている環境（ラズパイ）でだけ読み込まれる",
    ),
    ("/game", "パーティーゲームの入口"),
];

pub fn __data_COMMAND_META() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("/help").to_string(),
                    (serde_json::Value::Object(
                        vec![(
                            ("category").to_string(),
                            serde_json::to_value(&("support")).unwrap(),
                        )]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("!help").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("category").to_string(),
                                serde_json::to_value(&("support")).unwrap(),
                            ),
                            (
                                ("summary").to_string(),
                                serde_json::to_value(
                                    &("コマンドの一覧と使い方を表示します（詳しくは /help）"),
                                )
                                .unwrap(),
                            ),
                            (
                                ("options").to_string(),
                                (serde_json::Value::Object(
                                    vec![(
                                        ("command").to_string(),
                                        serde_json::to_value(&("使い方を見たいコマンド名"))
                                            .unwrap(),
                                    )]
                                    .into_iter()
                                    .collect(),
                                ))
                                .clone(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("/support").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("category").to_string(),
                                serde_json::to_value(&("support")).unwrap(),
                            ),
                            (
                                ("guild_only").to_string(),
                                serde_json::to_value(&(true)).unwrap(),
                            ),
                            (
                                ("usage").to_string(),
                                serde_json::to_value(&("/support（操作パネルを表示）")).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("/quick").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("category").to_string(),
                                serde_json::to_value(&("support")).unwrap(),
                            ),
                            (
                                ("summary").to_string(),
                                serde_json::to_value(
                                    &("全機能から検索して直接実行します（クイックパレット）"),
                                )
                                .unwrap(),
                            ),
                            (
                                ("usage").to_string(),
                                serde_json::to_value(&("/quick action:<機能名>")).unwrap(),
                            ),
                            (
                                ("options").to_string(),
                                (serde_json::Value::Object(
                                    vec![(
                                        ("action").to_string(),
                                        serde_json::to_value(
                                            &("実行する機能（入力すると候補が出ます）"),
                                        )
                                        .unwrap(),
                                    )]
                                    .into_iter()
                                    .collect(),
                                ))
                                .clone(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("/general").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("category").to_string(),
                                serde_json::to_value(&("economy")).unwrap(),
                            ),
                            (
                                ("usage").to_string(),
                                serde_json::to_value(&("/general（操作パネルを表示）")).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("!coin").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("category").to_string(),
                                serde_json::to_value(&("economy")).unwrap(),
                            ),
                            (
                                ("summary").to_string(),
                                serde_json::to_value(&("管理者が自分の残高を直接設定します"))
                                    .unwrap(),
                            ),
                            (
                                ("permissions").to_string(),
                                serde_json::to_value(
                                    &(vec![serde_json::Value::String(("bot_admin").to_string())]),
                                )
                                .unwrap(),
                            ),
                            (
                                ("hidden").to_string(),
                                serde_json::to_value(&(true)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("/game").to_string(),
                    (serde_json::Value::Object(
                        vec![(
                            ("category").to_string(),
                            serde_json::to_value(&("game")).unwrap(),
                        )]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("!doubt").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("category").to_string(),
                                serde_json::to_value(&("game")).unwrap(),
                            ),
                            (
                                ("summary").to_string(),
                                serde_json::to_value(
                                    &("ダウトの参加者を募集して始めます（3人以上）"),
                                )
                                .unwrap(),
                            ),
                            (
                                ("guild_only").to_string(),
                                serde_json::to_value(&(true)).unwrap(),
                            ),
                            (
                                ("guide_key").to_string(),
                                serde_json::to_value(&("doubt")).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("/vc").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("category").to_string(),
                                serde_json::to_value(&("voice")).unwrap(),
                            ),
                            (
                                ("usage").to_string(),
                                serde_json::to_value(&("/vc（操作パネルを表示）")).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("!ffversion").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("category").to_string(),
                                serde_json::to_value(&("voice")).unwrap(),
                            ),
                            (
                                ("hidden").to_string(),
                                serde_json::to_value(&(true)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("!gvcperm").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("category").to_string(),
                                serde_json::to_value(&("voice")).unwrap(),
                            ),
                            (
                                ("summary").to_string(),
                                serde_json::to_value(&("常設グローバルVCルームを作成します"))
                                    .unwrap(),
                            ),
                            (
                                ("permissions").to_string(),
                                serde_json::to_value(
                                    &(vec![serde_json::Value::String(("bot_admin").to_string())]),
                                )
                                .unwrap(),
                            ),
                            (
                                ("hidden").to_string(),
                                serde_json::to_value(&(true)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("/judge").to_string(),
                    (serde_json::Value::Object(
                        vec![(
                            ("category").to_string(),
                            serde_json::to_value(&("fun")).unwrap(),
                        )]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("!ai").to_string(),
                    (serde_json::Value::Object(
                        vec![(
                            ("category").to_string(),
                            serde_json::to_value(&("fun")).unwrap(),
                        )]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("!mood").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("category").to_string(),
                                serde_json::to_value(&("fun")).unwrap(),
                            ),
                            (
                                ("summary").to_string(),
                                serde_json::to_value(
                                    &("このチャンネルの直近3週間の雰囲気を AI が分析します"),
                                )
                                .unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("!ggrks").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("category").to_string(),
                                serde_json::to_value(&("fun")).unwrap(),
                            ),
                            (
                                ("options").to_string(),
                                (serde_json::Value::Object(
                                    vec![(
                                        ("keyword").to_string(),
                                        serde_json::to_value(&("検索する言葉")).unwrap(),
                                    )]
                                    .into_iter()
                                    .collect(),
                                ))
                                .clone(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("!logs").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("category").to_string(),
                                serde_json::to_value(&("admin")).unwrap(),
                            ),
                            (
                                ("summary").to_string(),
                                serde_json::to_value(&("サーバー側のログを取得します")).unwrap(),
                            ),
                            (
                                ("permissions").to_string(),
                                serde_json::to_value(
                                    &(vec![serde_json::Value::String(("bot_admin").to_string())]),
                                )
                                .unwrap(),
                            ),
                            (
                                ("usage").to_string(),
                                serde_json::to_value(&("!logs [行数] [重要度]")).unwrap(),
                            ),
                            (
                                ("hidden").to_string(),
                                serde_json::to_value(&(true)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("!usage_stats").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("category").to_string(),
                                serde_json::to_value(&("admin")).unwrap(),
                            ),
                            (
                                ("summary").to_string(),
                                serde_json::to_value(&("コマンドと機能の利用統計を表示します"))
                                    .unwrap(),
                            ),
                            (
                                ("permissions").to_string(),
                                serde_json::to_value(
                                    &(vec![serde_json::Value::String(("bot_admin").to_string())]),
                                )
                                .unwrap(),
                            ),
                            (
                                ("usage").to_string(),
                                serde_json::to_value(&("!usage_stats [reset]")).unwrap(),
                            ),
                            (
                                ("hidden").to_string(),
                                serde_json::to_value(&(true)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("!check_api").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("category").to_string(),
                                serde_json::to_value(&("admin")).unwrap(),
                            ),
                            (
                                ("summary").to_string(),
                                serde_json::to_value(&("入っているライブラリの一覧を表示します"))
                                    .unwrap(),
                            ),
                            (
                                ("permissions").to_string(),
                                serde_json::to_value(
                                    &(vec![serde_json::Value::String(("bot_admin").to_string())]),
                                )
                                .unwrap(),
                            ),
                            (
                                ("hidden").to_string(),
                                serde_json::to_value(&(true)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("!d1ping").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("category").to_string(),
                                serde_json::to_value(&("admin")).unwrap(),
                            ),
                            (
                                ("summary").to_string(),
                                serde_json::to_value(
                                    &("d1 サーバーの応答を確かめ、止まっていれば起動します"),
                                )
                                .unwrap(),
                            ),
                            (
                                ("permissions").to_string(),
                                serde_json::to_value(
                                    &(vec![serde_json::Value::String(("bot_admin").to_string())]),
                                )
                                .unwrap(),
                            ),
                            (
                                ("hidden").to_string(),
                                serde_json::to_value(&(true)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("!all_stats").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("category").to_string(),
                                serde_json::to_value(&("admin")).unwrap(),
                            ),
                            (
                                ("summary").to_string(),
                                serde_json::to_value(&("Bot とサーバーの状態を表示します"))
                                    .unwrap(),
                            ),
                            (
                                ("hidden").to_string(),
                                serde_json::to_value(&(true)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("!wbstate").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("category").to_string(),
                                serde_json::to_value(&("admin")).unwrap(),
                            ),
                            (
                                ("summary").to_string(),
                                serde_json::to_value(&("プレイヤーの WORLD BOX 状態を表示します"))
                                    .unwrap(),
                            ),
                            (
                                ("permissions").to_string(),
                                serde_json::to_value(
                                    &(vec![serde_json::Value::String(("bot_admin").to_string())]),
                                )
                                .unwrap(),
                            ),
                            (
                                ("usage").to_string(),
                                serde_json::to_value(&("!wbstate <ユーザーID>")).unwrap(),
                            ),
                            (
                                ("hidden").to_string(),
                                serde_json::to_value(&(true)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("!terminal").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("category").to_string(),
                                serde_json::to_value(&("admin")).unwrap(),
                            ),
                            (
                                ("summary").to_string(),
                                serde_json::to_value(&("持ち主専用の操作パネルを表示します"))
                                    .unwrap(),
                            ),
                            (
                                ("permissions").to_string(),
                                serde_json::to_value(
                                    &(vec![serde_json::Value::String(("bot_admin").to_string())]),
                                )
                                .unwrap(),
                            ),
                            (
                                ("hidden").to_string(),
                                serde_json::to_value(&(true)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("!guild").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("category").to_string(),
                                serde_json::to_value(&("admin")).unwrap(),
                            ),
                            (
                                ("summary").to_string(),
                                serde_json::to_value(
                                    &("Bot が入っているサーバーの一覧を表示します"),
                                )
                                .unwrap(),
                            ),
                            (
                                ("permissions").to_string(),
                                serde_json::to_value(
                                    &(vec![serde_json::Value::String(("bot_admin").to_string())]),
                                )
                                .unwrap(),
                            ),
                            (
                                ("hidden").to_string(),
                                serde_json::to_value(&(true)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub fn game_guides() -> Value {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<Value> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Value> {
                // project import `core.game.hub` resolved via crate::
                None
            }));
        match __try_res_0 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_1 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "ImportError") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Value> {
                                return Some(serde_json::Value::Object(
                                    vec![].into_iter().collect(),
                                ));
                                None
                            },
                        ));
                        match __h_res_3 {
                            Ok(__hr) => {
                                __try_ret_1 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_2 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_2 = Some(__payload);
                    }
                } else {
                    __try_pend_2 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_2 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_1 {
            return __v;
        }
    }
    {
        let __v = (getattr(
            module,
            "GAME_GUIDES",
            serde_json::Value::Object(vec![].into_iter().collect()),
        ))
        .clone();
        if __truthy(&(__v)) {
            __v
        } else {
            serde_json::Value::Object(vec![].into_iter().collect())
        }
    }
}

pub fn resolve_guide(meta: &Value) -> Option<String> {
    if __truthy(&(__get(&meta, "guide"))) {
        return Some(__str_of(
            &((meta)
                .get("guide")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "guide")))
                .clone()),
        ));
    }
    let mut key = __get(&meta, "guide_key");
    if __truthy(&(key)) {
        let mut guide = __get(
            &{
                let __v = (__get(&game_guides(), key)).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::Value::Object(vec![].into_iter().collect())
                }
            },
            "guide",
        );
        if __truthy(&(guide)) {
            return guide;
        }
    }
    {
        None
    }
}

fn main() {}
