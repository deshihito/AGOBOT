//! パーティーゲームの案内文（/game のハブと Web サイトのルールページで使う）。
//!
//! 将来 Lunancy の ``command_meta.py`` に移す前提で、Discord に依存しない素のデータだけを置いている。
//! キーは Web 側（web/data/commands.json）の項目名に合わせてある。
//! - ``category`` は commands.json のカテゴリ id ``game``（パーティーゲーム）。
//! - ``guide`` は Markdown（``##`` 見出し・箇条書き・表を使わない素直な書き方）で、Web ではそのまま描画する。
//!   Discord の埋め込みに入れるときは ``guide_for_discord()`` で見出しを太字にし、文字数の上限に収める。
//!
//! 各項目のキー
//! - ``id``: ゲームの識別子（/game の選択肢の値。Web のページ id にもなる想定）
//! - ``name``: 表示名
//! - ``category``: ``game``
//! - ``summary``: 1 行の説明
//! - ``players`` / ``min_players`` / ``max_players``: 人数の目安（上限なしは None）
//! - ``duration``: 所要時間の目安
//! - ``commands``: このゲームで使うコマンド（/game 以外の個別コマンド）
//! - ``guide``: ルール説明（Markdown）

use std::collections::HashSet;

use serde_json::Value;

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

pub const DISCORD_DESCRIPTION_LIMIT: i64 = 4096;

pub fn __global_GAME_GUIDES() -> &'static std::sync::Mutex<Value> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Value>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(serde_json::Value::Object(vec![(("jinrou").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("jinrou")).unwrap()), (("name").to_string(), serde_json::to_value(&("人狼")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("村人と人狼に分かれ、昼の話し合いと投票で人狼を探す正体隠しゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("5人以上（おすすめ6〜12人）")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(5)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(())).unwrap()), (("duration").to_string(), serde_json::to_value(&("15〜40分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n参加者は「村人陣営」「人狼陣営」「第三者陣営」に分かれます。村人は話し合いと投票で人狼を見つけて追放し、人狼は正体を隠して夜に村人を襲います。自分の役職は自分にしか見えません。\n\n## 人数\n5人以上で遊べます。人狼はおよそ4人に1人（最低1人）です。8人以上のプロモードでは、2人1組の役職（リア充・貴族と奴隷）が入ることがあります。\n\n## 所要時間\n1日（夜＋昼＋投票）が約4〜5分で、全体で15〜40分ほどです。\n\n## 遊び方\n1. `/game` で「人狼」を選び、モード（ローカル：このサーバーだけ／グローバル：他サーバーと合流）を選んで「募集する」を押します。自分にだけ設定パネルが出ます。\n2. モードを選びます。**ベーシック**は発展職なし、**プロ**は発展職（上位の役職）や裏役職が出ることがあります。必須にする役職・除外する役職も最大4つずつ選べます。\n3. 設定を確定すると、チャンネルに募集パネルが出ます。参加者は「参加する」を押します。\n4. 5人以上集まったら、ホストが「開始する」を押します。\n5. 「役職確認」ボタンで自分の役職を確認したら、特別ディスカッション（2分30秒）から始まります。\n6. その後は次の流れを、どちらかの陣営が勝つまで繰り返します。\n    - **夜（最大1分）**: 能力のある役職はボタンから行動を選びます。夜は発言できません（ネット民を除く）。\n    - **昼（2分30秒）**: 全員で話し合います。\n    - **投票（40秒）**: 一番票を集めた人が追放されます（同数のときは追放なし）。\n\n## 勝利条件\n- **村人陣営**: 人狼（人狼・デカ狼）をすべて追放・死亡させる\n- **人狼陣営**: 生きている人狼側の人数が、それ以外の人数と同じかそれより多くなる\n- **第三者陣営**: 役職ごとに個別の勝利条件があります（例: ハゲは追放されたら勝ち）\n\n## 役職\n主な役職です。全役職の説明は、サイトの役職ページ（https://agobot.app/jinrou/roles）で見られます。\n- **一般通過あごむに**（村人）: 能力なし\n- **占い師**（村人）: 毎晩1人を占い、白（人狼ではない）か黒（人狼）かが分かる\n- **霊媒師**（村人）: 前日に追放された人が白か黒かが分かる\n- **騎士**（村人）: 毎晩1人を襲撃から守る（自分は守れない）\n- **議長**（村人）: 昼に「スキップ」と発言すると議論を終えて投票へ。1回だけ「強制投票」で自分が追放先を決められる\n- **ネット民**（村人）: 夜に発言でき、昼は発言できない\n- **人狼**（人狼）: 毎晩1人を襲う。仲間の人狼が誰か分かる\n- **狂人**（人狼）: 人狼の味方をする人間。人狼が誰かは知らない\n- **ハゲ**（第三者）: 追放されたら勝ち\n- **メンヘラ**（第三者）: 自分を占った・守った・襲った人を道連れにする\n\n## 注意\n- 死亡・追放された人は、ゲームが終わるまで発言できません（発言は自動で消えます）。\n- ゲームが終わると全員の役職が公開され、ホストは「再戦」で同じ設定のまま次の募集を始められます。\n- 勝敗に応じてレーティングが変わります。`/game` の人狼画面の「レート」で、自分のレートとレート上位10人を見られます。\n- 進行中のゲームを止めるときは、`/game` の人狼画面の「ゲームを終了」を押します。\n- ローカルモードでは、フェーズの境界（役職を配った直後・夜の開始・夜明け・投票の確定）ごとに状態が保存されます。Bot が再起動した場合は直近の境界から対局が自動で再開されますが、そのフェーズの途中経過（その夜のアクションや発言）は失われます。グローバルモードは復旧の対象外です。\n\n## コマンド\n- `/game`: パーティーゲームの入口（ルール確認と募集）\n")).unwrap())].into_iter().collect())).clone()), (("wordwolf").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("wordwolf")).unwrap()), (("name").to_string(), serde_json::to_value(&("ワードウルフ")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("1人だけ違うお題を持つ「ウルフ」を、会話から見つけ出すゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("3人以上（おすすめ4〜8人）")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(3)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(())).unwrap()), (("duration").to_string(), serde_json::to_value(&("約6分（募集1分＋本編5分）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n全員にお題（単語）が配られますが、1人だけ（ウルフ）は少し違うお題を持っています。自分がウルフかどうかは自分にも分かりません。お題について話しながら、ウルフを見つけ出します。\n\n## 人数\n3人以上で遊べます。ウルフは毎回1人です。\n\n## 所要時間\n募集1分＋本編5分の、約6分です。\n\n## 遊び方\n1. `/game` で「ワードウルフ」を選び、お題のリスト（標準・崩壊：スターレイル・原神）を選んで「募集する」を押します。\n2. 1分以内に「参加」を押した人でゲームが始まります。\n3. 「自分のワードを確認」ボタンで、自分のお題を見ます。\n4. お題そのものは言わずに、お題について話し合います（制限時間5分。1分ごとに経過報告が出ます）。\n5. ウルフだと思う人を **メンション** すると「チャレンジ」になります（全体で3回まで）。\n\n## ルール\n- **チャレンジ成功**: メンションした相手がウルフなら、村人の勝ち\n- **チャレンジ失敗**: メンションした人が脱落し、以降は発言できなくなります\n- **ウルフの自爆**: ウルフが村人をメンションすると、ウルフの負け（村人の勝ち）\n- **ウルフの勝ち**: チャレンジを使い切る・生存者が2人以下になる・時間切れ のどれか\n- ゲームが終わると、ウルフが誰だったかが公開されます。\n\n## 注意\n- 返信に付く自動メンションでもチャレンジになります。ゲーム中に返信するときは、メンションをオフにしてください。\n\n## コマンド\n- `/game`: パーティーゲームの入口（ルール確認と募集）\n")).unwrap())].into_iter().collect())).clone()), (("uno").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("uno")).unwrap()), (("name").to_string(), serde_json::to_value(&("UNO")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("同じ色か同じ数字のカードを出していき、先に手札をなくした人が勝ち。")).unwrap()), (("players").to_string(), serde_json::to_value(&("2人以上（おすすめ2〜8人）")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(())).unwrap()), (("duration").to_string(), serde_json::to_value(&("10〜20分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\nおなじみのカードゲームです。場のカードと同じ色か同じ数字（記号）のカードを出していき、手札を最初になくした人が勝ちです。\n\n## 人数\n2人以上で遊べます。\n\n## 所要時間\n10〜20分ほどです。\n\n## 遊び方\n1. `/game` で「UNO」を選んで「募集する」を押します。\n2. 参加者は募集パネルの「参加する」を押します。1分後に自動で始まります（2人以上）。ホストは「即時スタート」「ゲームをキャンセル」もできます。\n3. 全員に7枚ずつ配られます。手番の人は、パネルのメニューから出すカードを選びます。\n4. 出せるカードがない・出したくないときは「山札から1枚引く（パス）」を選びます。\n5. 「手札を確認」ボタンで、自分の手札をいつでも見られます。\n\n## カードとルール\n- **Skip**: 次の人の番を飛ばす\n- **Reverse**: 順番が逆回りになる（2人のときは Skip と同じ）\n- **+2**: 次の人が2枚引く。次の人が +2 を出すと枚数が累積して、さらに次の人へ回る\n- **Wild**: 好きな色を指定する\n- **Wild+4**: 好きな色を指定し、次の人が4枚引く。Wild+4 で返すと累積する\n- **UNO宣言**: 手札が残り1枚になったら、5秒以内に「UNO!」ボタンを押します。押し忘れると1枚引きます\n\n## 時間切れと終了\n- 手番は3分以内です。過ぎると自動で山札から引いてパスします（累積中ならその枚数を引きます）。\n- Wild の色選びは30秒以内です。過ぎると、手札に一番多い色が自動で選ばれます。\n- 全員が続けて時間切れになると、放置とみなしてゲームを終了します。\n- 途中でやめるときは、`/game` の UNO 画面の「ゲームを終了」を押します（参加者・ホスト・管理者のみ）。\n\n## コマンド\n- `/game`: パーティーゲームの入口（ルール確認と募集）\n")).unwrap())].into_iter().collect())).clone()), (("doubt").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("doubt")).unwrap()), (("name").to_string(), serde_json::to_value(&("ダウト")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("決まった数字を宣言してカードを伏せて出す。嘘だと思ったら「ダウト」！")).unwrap()), (("players").to_string(), serde_json::to_value(&("3人以上（おすすめ3〜6人）")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(3)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(())).unwrap()), (("duration").to_string(), serde_json::to_value(&("10〜20分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string()), serde_json::Value::String(("!doubt").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\nトランプ（ジョーカー2枚入りの54枚）を全員に配り、決まった順番の数字を宣言しながらカードを1枚ずつ伏せて出します。宣言と違うカードを出す（嘘をつく）こともできます。手札を最初に出し切った人が勝ちです。\n\n## 人数\n3人以上で遊べます。\n\n## 所要時間\n10〜20分ほどです。\n\n## 遊び方\n1. `/game` で「ダウト」を選んで「募集する」を押します（`!doubt` でも同じです）。\n2. 参加者は「参加」を押します。1分後に始まり、全員にカードが配られます（3人以上）。\n3. 宣言する数字は 1 → 2 → … → 13 → 1 … の順に決まっています。\n4. 手番の人は「カードを置く」を押し、出すカードを1枚選びます。宣言と違う数字のカードでも出せます。\n5. カードが出されてから5秒間、他の人はパネルの「ダウト！」ボタンでダウトできます。\n6. 出したくないときは、自分の手番で「パス」ボタンを押します。\n\n## ルール\n- **ダウト成功（嘘だった）**: 出した人が場のカードを全部引き取る\n- **ダウト失敗（本当だった）**: 「ダウト」と言った人が場のカードを全部引き取る\n- **ジョーカー**: どの数字として出しても「本当」になります\n- **全員パス**: 全員が続けてパスすると、宣言する数字が1に戻ります\n- **勝ち**: ダウトされずに最後の1枚を出し切った人の勝ち。本当の最後の1枚をダウトされた場合も勝ちです\n- 「手札確認」ボタンで、自分の手札（数字順）をいつでも見られます。\n\n## コマンド\n- `/game`: パーティーゲームの入口（ルール確認と募集）\n- `!doubt`: ダウトの募集を始める\n")).unwrap())].into_iter().collect())).clone()), (("ngword").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("ngword")).unwrap()), (("name").to_string(), serde_json::to_value(&("NGワード")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("自分だけ知らないNGワードを、うっかり言ったら脱落する会話ゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("3〜8人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(3)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(8)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約4〜11分（募集1分＋本編3・5・10分）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n参加者一人ひとりに「NGワード」が付きます。他の人のNGワードは見えますが、自分のNGワードだけは分かりません。会話の中で相手にNGワードを言わせ、自分は言わないように最後まで生き残ります。\n\n## 人数\n3〜8人で遊べます。\n\n## 所要時間\n募集1分＋本編です。本編の制限時間は募集のときに 3分・5分・10分 から選べます（標準は3分）。\n\n## 遊び方\n1. `/game` で「NGワード」を選び、制限時間（3・5・10分）とモード（ワード／一文字）を選んで「募集する」を押します。\n2. 1分以内に「参加」を押した人でゲームが始まります。\n3. 「みんなのNGワードを見る」ボタンで、自分以外のNGワードを確認します。\n4. チャンネルでふつうに会話しながら、相手がNGワードを言うように話を振ります。\n\n## ルール\n- **脱落**: 自分のNGワードを含むメッセージを送ると脱落します（ひらがな・英字の大文字小文字は区別しません）\n- **一文字モード**: NGが言葉ではなく、ひらがな1文字（例:「あ」）になります。メッセージにその文字が1つでも入ると脱落です。カタカナはひらがなと同じ、小さい文字（ゃ・っ など）は大きい文字と同じに数えます。濁点つきは別の文字です（NGが「か」なら「が」はセーフ）。漢字や英字は読みを判定しないので数えません\n- 一文字モードの文字は、会話でほぼ必ず出る文字（の・は・に・て・た・い・か・し・る・と）と、めったに出ない文字（を・ぬ・へ・ゐ・ゑ）、「ん」を外した中から選ばれます\n- **勝ち**: 制限時間が終わった時点で残っている人全員、または最後の1人が勝ちです\n- 終わると全員のNGワードが発表されます\n\n## コマンド\n- `/game`: パーティーゲームの入口（ルール確認と募集）\n")).unwrap())].into_iter().collect())).clone()), (("shiritori").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("shiritori")).unwrap()), (("name").to_string(), serde_json::to_value(&("お題しりとり")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("お題（食べ物・動物など）に合う言葉だけでしりとり。つまったら脱落！")).unwrap()), (("players").to_string(), serde_json::to_value(&("3〜8人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(3)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(8)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約5分（募集1分＋本編）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\nランダムに決まるお題（食べ物・動物・スポーツなど）に合う言葉だけで、順番にしりとりをつなぎます。最後まで残った人が勝ちです。\n\n## 人数\n3〜8人で遊べます。\n\n## 所要時間\n募集1分＋本編（1人1回20秒まで）で、5分ほどです。\n\n## 遊び方\n1. `/game` で「お題しりとり」を選んで「募集する」を押します。\n2. 1分以内に「参加」を押した人でゲームが始まります。順番は参加した順です。\n3. お題と最初の言葉が出ます。自分の番になったら、20秒以内に続きの言葉をチャンネルに書きます。\n4. 答えのあと、ほかの生存者が「OK」「NG」でお題に合っているかを10秒で投票します。\n\n## ルール\n- 答えはひらがなかカタカナの2文字以上です（漢字は読めないので言い直しになります）\n- カタカナとひらがな、小さい文字（ゃ・っ など）は同じに見ます。「ー」は直前の母音にします（「らーめん」→「らあめん」）\n- 濁点・半濁点はゆるく見ます（「か」で終わったら「が」から始めてもOK）\n- 頭の文字が違うときは、脱落せずに言い直せます\n- **脱落**: 「ん」で終わる／もう出た言葉／20秒の時間切れ／投票で NG が OK より多い（同数・無投票はセーフ）\n- **勝ち**: 最後まで残った1人\n\n## コマンド\n- `/game`: パーティーゲームの入口（ルール確認と募集）\n")).unwrap())].into_iter().collect())).clone()), (("janken").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("janken")).unwrap()), (("name").to_string(), serde_json::to_value(&("じゃんけん")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("みんなで一斉にじゃんけん。最後まで勝ち残った人が優勝！1人なら Bot と対戦。")).unwrap()), (("players").to_string(), serde_json::to_value(&("1〜10人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(10)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約1分（募集30秒＋本編）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\nチャンネルのみんなで一斉にじゃんけんをします。勝った手の人だけが残り、最後の1人が優勝です。\n\n## 人数\n1〜10人で遊べます。1人のときは Bot が相手をします。\n\n## 所要時間\n募集30秒＋本編（1回20秒まで）で、1分ほどです。\n\n## 遊び方\n1. `/game` で「じゃんけん」を選んで「募集する」を押します。\n2. 30秒以内に「参加」を押した人でゲームが始まります。\n3. 「グー」「チョキ」「パー」のボタンで手を選びます。選んだ手は自分にしか見えず、公開までは変えられます。\n4. 全員が選ぶか20秒たつと、全員の手が一斉に公開されます。\n\n## ルール\n- **あいこ**: 全員同じ手、または3種類そろったときは、同じ人でもう一度\n- **時間切れ**: 20秒以内に手を出さなかった人は負\n\n## コマンド\n- `/game`: パーティーゲームの入口（ルール確認と募集）\n")).unwrap())].into_iter().collect())).clone()), (("wordle").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("wordle")).unwrap()), (("name").to_string(), serde_json::to_value(&("Wordle")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("5文字の英単語を6回以内に当てる推理ゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("1人〜")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(())).unwrap()), (("duration").to_string(), serde_json::to_value(&("約5分（上限10分）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n5 文字の英単語を、6 回以内に当てる推理ゲームです。推理するたびに文字ごとのヒントが出ます。重複する文字の判定は本家 Wordle と同じです。\n\n## 人数\n1 人から遊べます。モードが 3 つあります。\n- **みんなで（shared）**: チャンネルのだれでも推理でき、6 回のチャンスは全員で共有します。当てた人の勝ちです。\n- **ひとりで（solo）**: 始めた人だけが推理できます。\n- **デイリー（daily）**: その日の全員共通の問題を「みんなで」形式で推理します。結果（チームの手数）はその日の記録として残り、同じサーバーの参加者同士で比べられます。同じ日に何度遊んでも、良い方の結果だけが残ります。\n\n## 所要時間\n約 5 分です。全体の制限時間は 10 分で、過ぎると答えが公開されて終わります。\n\n## 遊び方\n1. `/game` で「Wordle」を選び、モード（みんなで／ひとりで／デイリー）を選んで始めます。\n2. 盤面の「推理する」ボタンから、英字 5 文字の単語を入力します。\n3. 文字ごとにヒントが付きます。緑は「文字も位置も合っている」、黄は「その文字はあるが位置が違う」、グレーは「その文字は無い」です。\n4. 単語リストに無い言葉は回数に数えません。使った文字とヒントは盤面に残るので、それを見ながら絞り込みます。\n5. 6 回以内に正解すれば勝ちです。6 回使い切ると答えが公開されます。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect())).clone()), (("shinkei").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("shinkei")).unwrap()), (("name").to_string(), serde_json::to_value(&("神経衰弱")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("裏向きのカードを2枚ずつめくり、同じ英字のペアを集める記憶ゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("1〜6人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(6)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約10分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n裏向きのカード 24 枚（A〜L の英字 12 ペア）を 2 枚ずつめくり、同じ英字のペアを集める記憶ゲームです。\n\n## 人数\n1〜6 人で遊べます。1 人のときはひとり遊び（勝利は記録されません）、2 人以上で対戦になります。\n\n## 所要時間\n募集 30 秒＋対戦で約 10 分です。手番は 1 人 30 秒です。\n\n## 遊び方\n1. `/game` で「神経衰弱」を選び、「募集する」を押します。30 秒以内に「参加」を押した人で始まります。\n2. 自分の手番に、ボタンでカードを 2 枚めくります。\n3. 同じ英字なら得点してもう一度めくれます。外れたら少し見せてから裏に戻り、次の人の手番になります。\n4. 手番の 30 秒が過ぎると、自動でカードをめくります（サーバー設定で代打ちがオフのときは手番を飛ばします）。\n5. 全部のペアがそろったら終わりです。ペアの数が一番多い人の勝ち（同点のときは全員勝ち）で、2 人以上の対戦では勝利が記録されます。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect())).clone()), (("babanuki").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("babanuki")).unwrap()), (("name").to_string(), serde_json::to_value(&("ババ抜き")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("同じ数字のペアを捨てていき、最後にジョーカーを持っていた人が負け。")).unwrap()), (("players").to_string(), serde_json::to_value(&("2〜6人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(6)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約10分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n配られたカードのうち同じ数字のペアを捨てていき、隣の人からカードを引き合うゲームです。最後までジョーカー（ババ）を持っていた人が負けです。カードは S5・HK のような文字で表します（S=スペード、H=ハート、D=ダイヤ、C=クラブ）。\n\n## 人数\n2〜6 人で遊べます。参加が 1 人だけのときは Bot が相手をします。\n\n## 所要時間\n募集 30 秒＋対戦で約 10 分です。手番は 1 人 30 秒です。\n\n## 遊び方\n1. `/game` で「ババ抜き」を選び、「募集する」を押します。30 秒以内に「参加」を押した人で始まります。\n2. 配られた時点でそろっているペアは、自動で捨てられます。自分の手札は「手札を見る」で本人だけが確認できます。\n3. 自分の手番では、次の人（手札が残っている人）の手札から、位置のボタンで 1 枚引きます。引く前に相手の手札は混ぜられるので、ボタンからは中身は分かりません。\n4. 引いたカードでペアがそろえば自動で捨てられます。手番の 30 秒が過ぎると、自動で 1 枚引きます。\n5. 最初に手札がなくなった人の勝ちです。全員の手札がなくなり、最後にジョーカーを持っていた人が負けです。人間 2 人以上の対戦では勝利が記録されます。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect())).clone()), (("guess").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("guess")).unwrap()), (("name").to_string(), serde_json::to_value(&("数字当て")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("1〜3の数字を当ててAGOコインを賭ける、1人用のギャンブル。")).unwrap()), (("players").to_string(), serde_json::to_value(&("1人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("duration").to_string(), serde_json::to_value(&("数秒")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n1〜3 の数字のどれが正解かを当てる、1 人用のギャンブルです。AGO コインを賭けて遊び、結果はその場で残高に反映されます。\n\n## 人数\n1 人で遊びます。\n\n## 所要時間\n1 回ごとに数秒で完結します。\n\n## 遊び方\n1. `/game` で「数字当て」を選びます。\n2. フォームに賭け額（1 以上の整数）と、予想する数字（1・2・3 のどれか）を入力します。\n3. すぐに結果が出ます。当たれば賭け額の 2.8 倍が増え、外すと賭け額の 1.5 倍が引かれます。\n\n## ルール\n- 負けても残高がマイナスにならない額までしか賭けられません。残高に対して賭け額が大きいと、上限の案内が出ます。\n- 残高が 0 のときは賭けられません。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect())).clone()), (("flash").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("flash")).unwrap()), (("name").to_string(), serde_json::to_value(&("フラッシュ暗算")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("一瞬ずつ表示される数字をすべて足す、1人用の暗算ゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("1人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約1分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n数字が 1 つずつ短く表示されるので、その合計を暗算で当てる 1 人用のゲームです。個数・表示の間隔・桁数は自分で設定できます。\n\n## 人数\n1 人で遊びます。\n\n## 所要時間\n約 1 分です（表示にかかる時間は、個数と間隔の設定で変わります）。\n\n## 遊び方\n1. `/game` で「フラッシュ暗算」を選びます。\n2. フォームで、数字の個数（1〜20）、表示の間隔（秒、1.0 以上）、桁数（1〜6）を入力します。\n3. 数字が 1 つずつ表示されます。出た数字を全部足して覚えてください。\n4. 表示が終わったら、30 秒以内に答えをチャットに送信します。\n5. 正解か不正解かと、正しい合計が発表されます。30 秒過ぎると時間切れになり、正解だけが発表されます。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect())).clone()), (("minesweeper").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("minesweeper")).unwrap()), (("name").to_string(), serde_json::to_value(&("マインスイーパー")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("地雷を避けて全てのマスを開く、画像盤面の1人用パズル。")).unwrap()), (("players").to_string(), serde_json::to_value(&("1人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約1〜10分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n盤面に隠れた地雷を避けながら、地雷以外の全てのマスを開く 1 人用のパズルです。開いたマスの数字は、周囲8マスにある地雷の数を表します。盤面は画像で表示されます。\n\n## 人数\n1 人で遊びます。盤面を操作できるのは始めた人だけです。\n\n## 所要時間\n難易度により約1〜10分です。\n\n## 遊び方\n1. `/game` で「マインスイーパー」を選び、「募集する」を押します。\n2. 難易度を選びます（かんたん: 5列×4行・地雷4個／ふつう: 5列×4行・6個／むずかしい: 5列×4行・8個／ひろびろ: 9列×9行・10個／エキスパート: 16列×12行・35個）。\n3. X（横）のセレクト→Y（縦）のセレクトでマスを選び（画像の見出しが座標です。Xは列の A〜、Yは行の 1〜 で、盤面画像の左上の隅に X/Y の軸ラベルがあります。選択中のマスは黄色い枠で光ります）、「開く」を押して開きます。**最初の1手は必ず安全**です（地雷はその後で配置されます）。\n4. 地雷だと思うマスには「旗モード」を ON にしてマスを選び、旗ボタンで旗を立てられます（もう一度押すと外れます）。\n5. 地雷以外の全てのマスを開けばクリアです。タイムが計測され、難易度ごとのベストタイムとクリア回数が自分の記録として残ります。\n6. 地雷を踏むか「あきらめる」を押すと終了し、地雷の位置が表示されます。\n\n## 注意\n- 盤面は10分で操作できなくなります。\n- 再起動をまたいだ復旧には対応していません。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect())).clone()), (("daifugo").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("daifugo")).unwrap()), (("name").to_string(), serde_json::to_value(&("大富豪")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("場より強いカードを同じ枚数で出していき、早く手札をなくした人ほど上の身分になるトランプゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("3〜6人（不足分はBotが入る）")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(3)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(6)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約15分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n場に出ているカードより強いカードを同じ枚数で出していき、手札を早くなくした人ほど上の身分になるトランプゲームです。カードは「スペード5」「ハートK」のようなスート名のテキストに加えて、場のカードと自分の手札は実際のカード画像でも表示されます。\n\n## 人数\n3〜6 人で遊べます。人数が足りないときは Bot が入ります。\n\n## 所要時間\n募集 30 秒＋対戦で約 15 分です。手番は 1 人 30 秒です。\n\n## 遊び方\n1. `/game` で「大富豪」を選び、ルールオプション（8切り / スペ3返し）を確認して「募集する」を押します。30 秒以内に「参加」を押した人で始まります。\n2. 自分の手番に、「手札から出す」からカードを選びます。出せるのは、場と同じ枚数で、より強い数字の組み合わせだけです（1 枚・ペア・3 枚・4 枚は同じ数字でそろえます）。出せない・出したくないときはパスします。\n3. 数字の強さは 3 が一番弱く、2 が一番強く、ジョーカーはさらに上です（ジョーカーは 1 枚出しだけ）。\n4. 4 枚出しで「革命」が起き、数字の強さが逆になります。もう一度 4 枚出しすると元に戻ります（ジョーカーはいつでも最強です）。\n5. ほかの全員がパスすると場が流れ、最後に出した人から出し直します。\n6. 手番の 30 秒が過ぎると自動でパスします（場が空で自分が親のときは、一番弱いカードを出します）。\n\n## ローカルルール（募集時に選択）\n- **8切り**（既定 ON）: 8 を含む手を出すと、その場で場が流れ、出した人が続けて出し直します（出した人が上がった場合だけ、次の人から）。\n- **スペ3返し**（既定 OFF）: 場がジョーカー1枚のときだけ、スペードの3を1枚で出して返すことができます。\n\n## 勝利条件\n手札をなくした順に、大富豪・富豪・平民・貧民・大貧民の身分が付きます。1 位（大富豪）の勝利が記録されます（人間 2 人以上の対戦のときだけ）。\n\nなお、Bot を除く全員が 2 回連続でパスした場合は、対局を自動終了し、残っている全員に残り手札の少ない順で順位を付けます（Bot のプレイやパスは連続パスの数え方に影響しません）。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect())).clone()), (("othello").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("othello")).unwrap()), (("name").to_string(), serde_json::to_value(&("オセロ")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("黒白の石で挟んでひっくり返し、最後に石が多い方が勝ち。")).unwrap()), (("players").to_string(), serde_json::to_value(&("2人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約2〜10分（募集30秒）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n黒白の石を盤に置き、相手の石を挟んでひっくり返します。最後に石の数が多い方の勝ちです。2人対戦のほか、CPU対戦も選べます。\n\n## 人数\n2人で遊べます（CPU対戦は1人）。\n\n## 所要時間\n約2〜10分（募集30秒）。\n\n## 遊び方\n1. `/game` で「オセロ」を選び、「2人対戦」または「CPU対戦」を選びます。CPU対戦では難易度を1〜10から指定できます。\n2. 2人対戦では募集に参加し、CPU対戦ではすぐに開始します。\n3. 盤面画像の番号をセレクトメニューから選んで石を置きます。操作できるのは現在の手番のプレイヤーだけです。\n\n## 勝敗の記録\n- 2人対戦の勝利はサーバーごとのランキングに記録されます。CPU戦は記録されません。引き分けは勝数には付きませんが、レートには反映されます。\n- 対人戦では Elo レート（初期値1500）も変動します。結果発表とランキング画面で確認できます。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect())).clone()), (("poker").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("poker")).unwrap()), (("name").to_string(), serde_json::to_value(&("ポーカー")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("チップ制の5枚ドローポーカー。バイインしてハンドを重ね、チップをコインに精算。")).unwrap()), (("players").to_string(), serde_json::to_value(&("2〜6人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(6)).unwrap()), (("duration").to_string(), serde_json::to_value(&("1ハンド約3分（テーブル制・継続可）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\nAGOコインでバイインしてチップに換え、5枚ドローポーカーのハンドを繰り返すテーブル形式です。退出時やテーブル終了時に、残ったチップはコインに精算されます。\n\n## 人数\n2〜6人で遊べます。\n\n## 所要時間\n1ハンド約3分。テーブルは続ける人がいる限り何ハンドでも続きます。\n\n## 遊び方\n1. `/game` で「ポーカー」を選び、募集に参加します。\n2. 全員がバイイン額（100 / 500 / 1000 AGO→チップ、等価）を選ぶとテーブル開始です。バイインしなかった人は参加できません。\n3. 各ハンドは全員のアンティ（10チップ）から始まり、5枚配られます。\n4. ベットは順番に1ラウンドだけ行います。「コール／チェック」「レイズ（+20、最大3回）」「フォールド」から選びます（60秒で自動フォールド、コール不要なら自動チェック）。\n5. 残った人はカードを最大3枚まで交換し、役の強さで勝負します。ポットはサイドポット方式で分配し、同役・同点は山分け（端数は着席順に1チップずつ）です。\n6. ハンドの合間に「次のハンドへ」で継続、スタック100未満ならリバイイン、「退出」でチップをコインに精算できます。\n\n## ルールと注意\n- レーキ: ポットの分配時、各勝者の受取から5%（切り捨て）が差し引かれて消えます。\n- ハンドの勝者（ポットを獲得した人）はサーバーごとのランキングにハンド勝利数として記録されます。\n- Botの再起動でテーブルが消えても、精算前のチップは台帳に残り、次回起動時に全額が自動で返金されます。\n- チップが増えることはありません（ポットの総額＝全員の拠出総額で、レーキ分だけ減ります）。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect())).clone()), (("shogi").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("shogi")).unwrap()), (("name").to_string(), serde_json::to_value(&("将棋")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("日本の将棋。駒を動かして相手の王を詰める2人対戦。")).unwrap()), (("players").to_string(), serde_json::to_value(&("2人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約10〜30分（募集30秒）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n標準の将棋ルールで2人対戦、またはCPU対戦をします。先手（Sente）と後手（Gote）に分かれ、盤面の駒を動かして相手の王将を詰めます。\n\n## 人数\n2人で遊べます。\n\n## 所要時間\n約10〜30分（募集30秒）。\n\n## 遊び方\n1. `/game` で「将棋」を選び、「2人対戦」または「CPU対戦」を選びます。CPU対戦では難易度を1〜10から指定できます。\n2. 2人対戦では30秒以内に2人集まると、CPU対戦ではすぐに開始します。\n3. 盤面画像が表示され、手番の人が指します。CPU対戦では後手をCPUが担当します。\n4. 駒の移動は盤面の番号セレクトが基本です。「座標を入力」ボタンでは X（横・左から）→Y（縦・上から）の順に1〜9の数字2桁でも指定できます（盤面アート自体の筋・段の見た目は従来どおりで、Xが横軸・Yが縦軸に対応します）。\n\n## 注意\n- 成り・持ち駒・厳密な詰み判定は簡略化されています。今後拡張予定です。\n- 対人戦の勝利はサーバーごとのランキングに記録されます。CPU戦は記録されません。\n- 対人戦では Elo レート（初期値1500）も変動します。結果発表とランキング画面で確認できます。\n\n## コマンド\n- `/game`: パーティーゲームの入口（ルール確認と募集）\n        ")).unwrap())].into_iter().collect())).clone()), (("chess").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("chess")).unwrap()), (("name").to_string(), serde_json::to_value(&("チェス")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("駒を動かして相手のキングを詰ませる、2人対戦の西洋ボードゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("2人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約10〜30分（募集30秒）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n白と黒に分かれ、相手のキングを逃げられない状態（チェックメイト）にするゲームです。提供されたチェス盤と駒の画像を使って盤面を表示します。\n\n## 人数\n2人で遊べます。募集主が白、2人目が黒です。\n\n## 所要時間\n募集30秒＋各手90秒を目安に、全体で10〜30分ほどです。\n\n## 遊び方\n1. `/game` で「チェス」を選びます。\n2. 「2人対戦」または「CPU対戦」を選びます。CPU対戦では難易度を1〜10から指定できます。\n3. 2人対戦では30秒以内にもう1人が「参加」を押すと、CPU対戦ではすぐに対局が始まります。\n4. 盤面画像のラベルに対応するセレクトメニューで、動かす駒を選びます（候補が多いときはメニューのページ送りで切り替えます）。\n5. 続けて表示される移動先のセレクトメニューで行き先を選んで駒を動かします。ポーンが最奥段に着くとクイーンに昇格します。\n6. 相手のキングを取られる状態にして、合法な逃げ道がなくなれば勝利です。\n\n## ルール\n- ポーン、ナイト、ビショップ、ルーク、クイーン、キングは通常のチェスの動きで移動します。\n- 自分のキングが攻撃される手は選べません。\n- 手番は白から始まり、1手ごとに交代します。90秒以内に操作してください。\n- キャスリングとアンパッサンには対応していません。ポーンの昇格先はクイーンです。\n- CPUの難易度は1（ランダム寄り）〜10（深く読む）です。\n- 対人戦の勝利はサーバーごとのランキングに記録されます。CPU戦は記録されません。引き分け（ステイルメイト）は勝数には付きませんが、レートには反映されます。\n- 対人戦では Elo レート（初期値1500）も変動します。結果発表とランキング画面で確認できます。\n\n## コマンド\n- `/game`: パーティーゲームの入口（ルール確認と募集）\n")).unwrap())].into_iter().collect())).clone())].into_iter().collect())))
}

pub const GAME_ORDER: &[&str] = &[
    "jinrou",
    "wordwolf",
    "uno",
    "doubt",
    "ngword",
    "shiritori",
    "janken",
    "wordle",
    "shinkei",
    "babanuki",
    "guess",
    "flash",
    "minesweeper",
    "daifugo",
    "othello",
    "poker",
    "shogi",
    "chess",
    "quiz",
    "bingo",
    "majority",
    "onenight",
    "loveletter",
    "codenames",
    "twochoice",
    "thirtyone",
    "koikoi",
    "gomoku",
    "connect4",
    "sudoku",
    "game2048",
    "nonogram",
    "highlow",
    "justone",
    "ito",
    "insider",
    "gauge",
    "ruins",
    "hanabi",
    "hoshi",
    "liequiz",
    "cipher",
    "wirecut",
    "liardice",
    "mendou",
    "yotsuba",
    "nyokki",
    "trpg",
];

pub const PREVIEW_LABEL: &str = "開発先行公開";

pub const PREVIEW_NOTICE: &str = "予期せぬバグが発生することがあります、実装中の機能です";

pub fn __data_PREVIEW_GAMES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "wirecut".to_string(),
            "liardice".to_string(),
            "ito".to_string(),
            "hanabi".to_string(),
            "hoshi".to_string(),
            "trpg".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub fn is_preview_game(game_id: String) -> bool {
    __data_PREVIEW_GAMES().contains(&game_id)
}

pub fn preview_notice_line(game_id: String) -> Option<String> {
    if !(is_preview_game(game_id)) {
        return { None };
    }
    Some(format!("⚠ **{}**: {}", PREVIEW_LABEL, PREVIEW_NOTICE))
}

pub fn guide_for_discord(game_id: String, limit: i64) -> String {
    let mut skip = std::collections::HashSet::from([
        "人数".to_string(),
        "所要時間".to_string(),
        "コマンド".to_string(),
    ]);
    let (mut sections, mut current, mut title) = (vec![], vec![], ());
    for line in ((__global_GAME_GUIDES().lock().unwrap().clone())
        .get(game_id.as_str())
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", game_id.as_str())))
        .clone())
    .get("guide")
    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "guide")))
    .clone()
    .strip()
    .splitlines()
    {
        if line.startswith("## ") {
            if __truthy(
                &({
                    let __v = (title.is_some()).clone();
                    if __v {
                        serde_json::to_value(&(__v)).unwrap()
                    } else {
                        serde_json::to_value(&(current)).unwrap()
                    }
                }),
            ) {
                sections.push((title, current));
            }
            let (mut title, mut current) = (todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported").strip(), vec![]);
        } else {
            current.push(line);
        }
    }
    sections.push((title, current));
    let mut parts = vec![];
    for (title, lines) in sections {
        if skip.contains(&title) {
            continue;
        }
        let mut body = lines.join("\n").trim().to_string();
        parts.push(if title {
            format!("**{}**\n{}", title, body)
        } else {
            body
        });
    }
    if is_preview_game(game_id) {
        {
            let __i = 0;
            let __len = parts.len() as i64;
            let __pos = if __i < 0 {
                (__len + __i).max(0)
            } else {
                __i.min(__len)
            };
            parts.insert(
                __pos as usize,
                format!("⚠ **{}**\n{}", PREVIEW_LABEL, PREVIEW_NOTICE),
            );
        };
    }
    let mut more = "\n\n…（続きは各ゲームのヘルプをご覧ください）";
    let mut text = "";
    for part in parts {
        let mut candidate = if !(text).is_empty() {
            format!("{}\n\n{}", text, part)
        } else {
            part
        };
        if ((candidate).len() as i64) > limit - ((more).chars().count() as i64) {
            return ((!(text).is_empty() || todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"))) + more;
        }
        text = candidate;
    }
    text.to_string()
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        {
            let __k = "quiz";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("quiz")).unwrap()), (("name").to_string(), serde_json::to_value(&("クイズ大会")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("4択クイズに全員で同時回答し、得点を競う大会形式のゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("1人以上（おすすめ3〜10人）")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(())).unwrap()), (("duration").to_string(), serde_json::to_value(&("約5分（10問）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n4択クイズが10問出題され、全員が同時にボタンで回答します。速く正解するほど高得点で、連続正解でもボーナスが付きます。\n\n## 人数\n1人から遊べます。人数が多いほど盛り上がります。\n\n## 所要時間\n10問で約5分です（1問20秒＋答え合わせ）。\n\n## 遊び方\n1. `/game` で「クイズ大会」を選び、「募集する」を押します。\n2. 参加者は「参加する」を押します。ホストが「開始する」を押すか、60秒たつと始まります。\n3. 各問題は4つのボタンから1つを選んで回答します（1問につき1回まで、制限時間20秒）。\n4. 全員が答えるか時間切れになると、正解と最高得点者が発表されます。\n5. 10問終わると最終結果が発表され、優勝者はサーバーランキングに記録されます。\n\n## 得点\n- 正解: 100点\n- 速度ボーナス: 制限時間の残り割合に応じて最大 +50点\n- 連続正解ボーナス: 連続2問目以降、1問ごと +10点（最大 +50点）。不正解や無回答で連続は切れます\n\n## 注意\n- 途中参加できます。問題の回答ボタンを押した時点から、その問題以降の得点が付きます。\n- 問題は一般常識・科学・歴史地理・言葉文化・スポーツ芸能のバンクからランダムに出題されます。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "bingo";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("bingo")).unwrap()), (("name").to_string(), serde_json::to_value(&("ビンゴ")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("自動で進む抽選でカードのラインを揃える、全員参加型の古典ゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("2人以上")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(())).unwrap()), (("duration").to_string(), serde_json::to_value(&("約5〜15分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n5×5のカード（中央はフリースポット）を配り、自動で抽選される数字をマークしていきます。縦・横・斜めのどれか1ラインを最初に揃えた人が勝ちです。\n\n## 人数\n2人以上で遊べます。\n\n## 所要時間\n抽選は10秒に1球で、約5〜15分です。各抽選の7秒時点で「抽選中…」のローディング表示が出て、3秒後に同じメッセージが番号開示に切り替わります。\n\n## 遊び方\n1. `/game` で「ビンゴ」を選び、「募集する」を押します。\n2. 参加者は「参加する」を押します。ホストが「開始する」を押すか、60秒たつと始まります（2名未満だと開始できません）。\n3. 開始時に全員へカードが配られます。「手札を確認」ボタン（開始メッセージと、各番号の開示メッセージに付いています）で、いつでも自分のカードが画像で見られます（的中したマスは色付き、あと何個でビンゴかも分かります）。カードが見られるのは自分だけです。\n4. 抽選は自動で進みます。各番号の開示には「出た番号の全体盤」の画像が付き、出た番号を一覧で確認できます。あと1つで揃うと「リーチ」が発表されます。\n5. 最初にラインを揃えた人（同じ抽選で複数人揃えば全員）が勝者となり、サーバーランキングに記録されます。\n\n## 注意\n- 賞金などのコイン要素はありません。\n- 再起動をまたいだ復旧には対応していません（対局は短時間で終わります）。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "majority";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("majority")).unwrap()), (("name").to_string(), serde_json::to_value(&("マジョリティ連想")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("お題に「みんなが書きそうな答え」を出し、多数派と一致させるゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("3人以上")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(3)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(())).unwrap()), (("duration").to_string(), serde_json::to_value(&("約5分（5ラウンド）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\nお題に対して「自分が好きな答え」ではなく「みんなが書きそうな答え」を出すゲームです。同じ答えを書いた人が多いほど、その答えを書いた全員が高得点になります。\n\n## 人数\n3人以上で遊べます。\n\n## 所要時間\n5ラウンドで約5分です（1ラウンド45秒＋結果発表）。\n\n## 遊び方\n1. `/game` で「マジョリティ連想」を選び、「募集する」を押します。\n2. 参加者は「参加する」を押します。ホストが「開始する」を押すか、60秒たつと始まります（3名未満だと開始できません）。\n3. お題が出たら「答えを出す」ボタンから答えを1つ入力します（45秒以内、1ラウンドにつき1回）。\n4. 全員が出すか時間切れになると、答えごとの人数と得点が発表されます。\n5. 5ラウンドの合計点で順位が決まり、最上位の人はサーバーランキングに記録されます。\n\n## 得点\n- 同じ答えを書いた人数が、そのまま得点になります（例: 4人が同じ答えなら4人全員に +4点）。\n- 1人だけの答えは 0 点です。\n\n## 注意\n- 答えの一致判定は、前後の空白・英字の大文字小文字・全角半角をそろえたうえでの完全一致です。ひらがな/漢字の違いなどは別の答えとして扱います。\n- 途中参加できます。回答したラウンドから得点が付きます。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "onenight";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("onenight")).unwrap()), (("name").to_string(), serde_json::to_value(&("ワンナイト人狼")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("夜は1回だけ、約5分で終わる短縮版の人狼ゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("3〜6人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(3)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(6)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約5分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n本編の人狼を1夜に凝縮した短縮版です。夜の行動が1回だけあり、そのあと議論と投票で処刑する人を決めて終わります。\n\n## 人数\n3〜6人で遊べます。カードは人数＋2枚を使い、余った2枚は中央に伏せて置かれます。\n\n## 所要時間\n約5分です（夜の行動〜90秒、議論120秒、投票60秒）。\n\n## 遊び方\n1. `/game` で「ワンナイト人狼」を選び、「募集する」を押します。ホストが「開始する」を押すか、60秒たつと始まります。\n2. 夜: 全員が「役職確認と夜の行動」ボタンを押し、自分の役職を確認して夜の行動をします。\n3. 朝: 議論の時間です。夜に見た情報や交換の有無を手がかりに話し合います。\n4. 投票: 処刑したい人を全員が選びます。最多票の人が処刑されます（同票の人は全員処刑）。\n5. 全員の最終的な役職が公開され、勝敗が決まります。勝者はサーバーランキングに記録されます。\n\n## 役職（夜の行動）\n- **人狼**（2枚）: 仲間の人狼が分かります。1人だけのときは中央のカード1枚を見られます。\n- **占い師**: プレイヤー1人の役職か、中央のカード2枚を見られます。\n- **怪盗**: プレイヤー1人と自分のカードを交換し、交換後の役職を確認します。**勝敗は交換後の役職で決まります**。\n- **村人**: 特別な能力はありません。\n\n## 勝利条件\n- **村人陣営**: 処刑された人の中に人狼が含まれていれば勝ち。プレイヤーの中に人狼が1人もいなかった場合（平和な夜）も村人陣営の勝ちです。\n- **人狼陣営**: 人狼が1人も処刑されなければ勝ち。\n\n## 注意\n- 占い師が見られるのは、怪盗の交換前の役職です。\n- 本編の人狼とは別のゲームです。レーティング（レート）は付きません。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "loveletter";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("loveletter")).unwrap()), (("name").to_string(), serde_json::to_value(&("アゴ姫への手紙")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("手札1枚の読み合いでアゴ姫に手紙を届ける、短時間の心理戦カードゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("2〜4人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(4)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約5分（募集30秒）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\nアゴ王国の姫に手紙を届けるため、側近たちの力を借りて最後まで残るか、ラウンド終了時に一番格の高い側近を手元に残すゲームです。ラウンドに勝つたび手紙が1通届き、先に必要通数を届けた人の勝ちです（AGO短縮ルール: 2人: 3通、3人: 2通、4人: 2通）。6ラウンドで決着しない場合は、その時点で手紙が一番多い人の勝ちです（同数のときは最終ラウンドの勝者）。\n\n## 人数\n2〜4人で遊べます。\n\n## 所要時間\n1ゲーム約5分です（募集30秒、手番は1分で自動プレイ）。\n\n## 遊び方\n1. `/game` で「アゴ姫への手紙」を選び、「募集する」を押します。30秒の募集で2人以上集まると始まります。\n2. 自分の番では山札から1枚引き、手札2枚のうち1枚を選んで出します。「手札を見る」で自分のカードを確認し、「カードを出す」ボタンから本人だけに見える画面で対象や推測を選んで確定します。\n3. カードの効果で相手を脱落させたり、手札を見たり交換したりします。脱落した人はそのラウンドから抜けます。\n4. 山札が尽きたら残った人同士で手札の数字を比べ、大きい人の勝ちです（同点のときは捨て札の合計が大きい方）。\n5. 他の人が出したカードや自分の捨て札は公開パネルで全員に見えます。のぞき見や見せ合いの結果は「通知を見る」ボタンで本人だけに届きます。\n\n## カード（全16枚）\n- **1 門番 ×5**: 相手の手札を1つ当てると相手が脱落。\n- **2 密偵 ×2**: 相手の手札をのぞき見できる。\n- **3 騎士 ×2**: 相手と手札を見せ合い、数字が小さい方が脱落。\n- **4 侍女 ×2**: 次の自分の番まで効果の対象にならない。\n- **5 道化 ×2**: 誰か（自分でも可）に手札を捨てさせて、山札から引き直させる。アゴ姫を捨てさせたらその人は脱落。\n- **6 王子 ×1**: 誰か1人と手札を交換する。\n- **7 女伯爵 ×1**: 道化か王子を持っているときは、必ずこちらを出さなければならない。\n- **8 アゴ姫 ×1**: 捨てさせられると脱落。最後まで残せばラウンドに勝ちやすい。\n\n## 勝敗条件\n先に必要通数の手紙を届けたプレイヤーの勝ちです。勝者はサーバーランキングに記録されます。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "codenames";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("codenames")).unwrap()), (("name").to_string(), serde_json::to_value(&("コードネーム")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("リーダーのヒントから味方の単語を当てる、2チーム対抗の連想ゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("各チーム2人以上（合計4人以上）")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(4)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(())).unwrap()), (("duration").to_string(), serde_json::to_value(&("約10〜20分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n25枚の単語カードが並び、赤チームと青チームがそれぞれ自分のチームの単語を先に全部当てることを競います。リーダーだけが「どの単語がどのチームのものか」を示すキーカードを知っています。\n\n## 人数\n各チーム2人以上（リーダー1人＋エージェント1人以上）が必要です。\n\n## 所要時間\n約10〜20分です。時間制限はありません。\n\n## 遊び方\n1. `/game` で「コードネーム」を選び、「募集する」を押します。45秒の募集で赤・青それぞれ2人以上が参加すると始まります（各チームの最初の参加者がリーダーになります）。\n2. リーダーは「キーを見る」で自分のチームの単語を確認し、「ヒントを出す」からヒントの単語と個数（0〜9）を入力します。ヒントは、味方の単語複数に共通する言葉が理想です。盤面にある単語そのものをヒントにはできません。\n3. エージェントはセレクトから当てる単語を選びます。選べる回数は「ヒントの個数＋1回」まで。途中で「パス」もできます。\n4. 中立の単語や相手チームの単語を選ぶと手番が相手に移ります（相手の単語を選ぶと相手が助かります）。\n\n## 勝敗条件\n- 自分のチームの単語を全部当て切ったチームの勝ちです。\n- **暗殺者（💀）の単語を選んだチームは即負け**です。\n- 勝ったチームの全員が、サーバーランキングに記録されます。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "twochoice";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("twochoice")).unwrap()), (("name").to_string(), serde_json::to_value(&("究極の二択")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("「一生〇〇だけ」系のお題に全員で投票し、多数派か少数派かで盛り上がるゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("1人以上（多いほど楽しい）")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(())).unwrap()), (("duration").to_string(), serde_json::to_value(&("約2分（5題）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n2つの選択肢のお題が1セッションで5題出題されます。全員で投票し、結果の割合と、どっちが少数派だったかを見て楽しむゲームです。勝ち負けはありません。\n\n## 人数\n1人から遊べます。参加者が多いほど結果の割合が面白くなります。\n\n## 所要時間\n1題20秒の投票で、5題あわせて約2分です。\n\n## 遊び方\n1. `/game` で「究極の二択」を選び、「募集する」を押します（募集の待ち時間はなく、すぐ始まります）。\n2. 各お題の2つのボタンから、自分の答えを1つ選んで投票します（締め切りまで変更できます）。\n3. 20秒たつと結果が表示されます。投票数・割合・少数派だった選択肢が分かります。\n4. 5題終わるとセッション終了です。参加したことと少数派だった回数は自分のゲーム記録に残ります（ランキングには入りません）。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "thirtyone";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("thirtyone")).unwrap()), (("name").to_string(), serde_json::to_value(&("31ゲーム")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("順番に1〜3ずつ数字を進め、31を言った人が脱落するシンプルな勝ち残りゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("2〜8人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(8)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約3〜5分（募集30秒）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n全員で数字を0から順に数えていきます。自分の番では「+1」「+2」「+3」のボタンで1〜3個先まで進められます。\n\n## 人数\n2〜8人で遊べます。\n\n## 所要時間\n約3〜5分です（募集30秒、手番は30秒で自動で+1されます）。\n\n## 遊び方\n1. `/game` で「31ゲーム」を選び、「募集する」を押します。30秒の募集で2人以上集まると始まります。\n2. 自分の番に「+1」「+2」「+3」のボタンを押してカウントを進めます。進めた数字はパネルに表示されます。\n\n## 勝敗条件\n- **31を言った（31に到達させた）人は脱落**します。脱落が出たらカウントは0に戻り、残った人で続けます。\n- 最後まで残った1人が勝者です。勝者はサーバーランキングに記録されます。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "koikoi";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("koikoi")).unwrap()), (("name").to_string(), serde_json::to_value(&("こいこい")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("花札で同じ月の札を取り合い、役を作って得点を競う2人対戦。3局戦の短縮ルール。")).unwrap()), (("players").to_string(), serde_json::to_value(&("2人（対人またはCPU）")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約10分（3局戦）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n花札（全48枚）で、同じ月の札同士を合わせて取り、役を作って得点を競います。本来の12局戦ではなく**3局戦の短縮ルール**で、3局の合計得点で勝敗を決めます。場札と取り札は公開パネルに札の画像で表示され（取り札は光・種・短冊・カスの種別ごとに並びます）、手札も自分の画面で画像で確認できます。札名のテキストも併記されます。\n\n## 人数\n2人専用です。対人戦のほか、詳細画面で「CPU対戦」を選ぶとCPUとも対戦できます。\n\n## 所要時間\n3局で約10分です（手番は2分で自動プレイ）。\n\n## 遊び方\n1. `/game` で「こいこい」を選び、「募集する」を押します。対人戦は30秒の募集で2人集まると始まります。\n2. 親から順に、手札から1枚出し、場に同じ月の札があれば取れます（同じ月が2枚あるときは、取る札を自分だけの画面で選びます）。手札の画面では、場に同じ月の札があるものに金の枠が付くので、取れる札が一目で分かります。\n3. 次に山札から1枚めくり、同じ月の札があればそれも取れます。\n4. 役ができたら「こいこい（続行）」か「勝負（ここで確定）」を選びます。こいこいして負けると相手の得点が2倍になるので、引き際が大事です。\n5. 両者の手札が尽きたら局終了です。役のある方が、役の合計点（相手がこいこい済みなら2倍、7点以上ならさらに2倍）をもらいます。どちらも役なし、または同点のときは流局です。\n\n## 主な役\n- **五光** 10点 / **四光** 8点 / **雨入り四光** 7点 / **三光** 5点（雨の柳を含まない3枚）\n- **猪鹿蝶** 5点（＋種の札1枚ごとに1点）\n- **赤短・青短** 各5点（＋短冊1枚ごとに1点）\n- **短冊5枚** 5点 / **種5枚** 5点 / **カス10枚** 5点（いずれも超過1枚ごとに1点）\n- **月見で一杯・花見で一杯** 各5点\n\n## 勝敗条件\n3局の合計得点が多いプレイヤーの勝ちです。対人戦の勝者はサーバーランキングに記録されます（CPU戦は記録されません）。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "gomoku";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("gomoku")).unwrap()), (("name").to_string(), serde_json::to_value(&("五目並べ")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("15×15の盤に交互に石を置き、先に5つ並べた方が勝つ古典ボードゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("2人（対人またはCPU）")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約5〜15分（募集30秒）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n15×15の碁盤に黒（先手）と白（後手）が交互に石を置き、縦・横・斜めのいずれかに先に5つ並べた方が勝ちます。盤面は画像で表示されます。\n\n## 人数\n2人対戦です。詳細画面で「CPU対戦」を選ぶとCPUとも対戦できます（難易度により読みの強さが変わります）。\n\n## 所要時間\n約5〜15分です（募集30秒、1手60秒でランダムな手が自動で打たれます）。\n\n## 遊び方\n1. `/game` で「五目並べ」を選び、「募集する」を押します。対人戦は30秒の募集で2人集まると始まります。\n2. 自分の番では、X（横・1〜15）を選んでからY（縦・1〜15）を選ぶと石が置かれます。盤面画像の上端の数字がX、左端の数字がYです（画像の右上に X、左下に Y の軸ラベルがあります）。\n3. Botが再起動しても、進行中の対局は自動で復旧します。\n\n## 勝敗条件\n先に5つ並べたプレイヤーの勝ちです。盤がすべて埋まると引き分けです。対人戦の結果はサーバーランキングとレート（Elo方式・初期1500）に記録されます（CPU戦は記録されません）。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "connect4";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("connect4")).unwrap()), (("name").to_string(), serde_json::to_value(&("四目並べ")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("7列にコマを落とし、縦・横・斜めの4つ並びを先に作るボードゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("2人（対人またはCPU）")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約3〜10分（募集30秒）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n7列×6行の盤に、赤（先手）と黄（後手）が交互にコマを落とします。コマは一番下まで落ちるので、置きたいマスの「列」を選ぶだけです。縦・横・斜めのいずれかに先に4つ並べた方が勝ちです。\n\n## 人数\n2人対戦です。詳細画面で「CPU対戦」を選ぶとCPUとも対戦できます。\n\n## 所要時間\n約3〜10分です（募集30秒、1手60秒でランダムな列に自動で落ちます）。\n\n## 遊び方\n1. `/game` で「四目並べ」を選び、「募集する」を押します。対人戦は30秒の募集で2人集まると始まります。\n2. 自分の番では、列 X（1〜7）のセレクトで落とす列を選びます（列がそのまま X 座標です）。満杯の列には落とせません。\n3. Botが再起動しても、進行中の対局は自動で復旧します。\n\n## 勝敗条件\n先に4つ並べたプレイヤーの勝ちです。盤がすべて埋まると引き分けです。対人戦の結果はサーバーランキングとレート（Elo方式・初期1500）に記録されます（CPU戦は記録されません）。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "sudoku";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("sudoku")).unwrap()), (("name").to_string(), serde_json::to_value(&("数独")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("9×9のマスに1〜9を埋める定番パズル。難易度3段とデイリー問題つき。")).unwrap()), (("players").to_string(), serde_json::to_value(&("1人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約5〜20分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n9×9のマスに、縦・横・3×3ブロックのどこにも同じ数字が重ならないよう1〜9を埋めるパズルです。出題は解が1つだけになるよう生成されます。\n\n## 人数\n1人で遊びます。\n\n## 所要時間\n難易度によりますが、約5〜20分です。\n\n## 遊び方\n1. `/game` で「数独」を選び、「募集する」を押します。\n2. 難易度を選びます: **かんたん**（最初から45マス開いています）／**ふつう**（37マス）／**むずかしい**（31マス）／**デイリー**（日付で決まる全員共通の問題、ふつう相当）。\n3. X（横）を選んでからY（縦）を選び、数字を入力します。盤面画像の左上の隅に X/Y の軸ラベルがあります（上端の数字がX、左端の数字がY）。最初から開いているマスは変更できません。「消す」で入力を取り消せます。\n4. 「答え合わせ」を押すと、間違っているマスの数が分かります。\n5. 全部埋まって「答え合わせ」で間違いが0ならクリアです。「あきらめる」で答えを表示できます。\n\n## 記録\nクリアタイムが難易度ごとのベスト記録として残ります（デイリーは「デイリー」枠に記録）。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "game2048";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("game2048")).unwrap()), (("name").to_string(), serde_json::to_value(&("2048")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("タイルを滑らせて同じ数字を合体させ、2048タイルを目指すソロパズル。")).unwrap()), (("players").to_string(), serde_json::to_value(&("1人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約3〜10分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n4×4の盤でタイルを上下左右に滑らせ、同じ数字のタイル同士を合体させて大きな数字を作るパズルです。動かすたびに空きマスに新しいタイル（2または4）が出ます。\n\n## 人数\n1人で遊びます。\n\n## 所要時間\n約3〜10分です。\n\n## 遊び方\n1. `/game` で「2048」を選び、「募集する」を押します。\n2. 矢印ボタン（⬆⬇⬅➡）でタイル全体がその方向に滑り、同じ数字がぶつかると合体して2倍になります。合体した数字の合計がスコアに加算されます。\n3. 「やめる」で途中で終了できます。\n\n## 勝敗条件\n- **2048のタイルを作ると到達**です。そのまま続けて4096などを目指すこともでき、ゲームは終わりません。\n- **ゲームオーバー**: 盤がすべて埋まり、上下左右どの方向にも動かせず、合体できるタイルもなくなった時点で終了です。\n\n## 記録\nベストスコアと到達した最大タイルが自分のゲーム記録に残ります。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "nonogram";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("nonogram")).unwrap()), (("name").to_string(), serde_json::to_value(&("ノノグラム")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("行と列の数字ヒントからマスを塗って絵を浮かび上がらせるパズル（お絵かきロジック）。")).unwrap()), (("players").to_string(), serde_json::to_value(&("1人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約2〜10分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n各行・各列の先頭にある数字は、その列で「連続して塗るマスの長さ」を左から（上から）の順に表します。ヒントを手がかりに正しいマスを全部塗ると、ピクセルアートが完成します。\n\n## 人数\n1人で遊びます。\n\n## 所要時間\n約2〜10分です（5×5は短め、8×8は考えごたえあり）。\n\n## 遊び方\n1. `/game` で「ノノグラム」を選び、「募集する」を押します。\n2. サイズ（5×5／8×8）を選びます。問題は同梱のピクセルアートからランダムに出題されます。\n3. X（横）とY（縦）のセレクトでマスを選び、「塗る」「バツ（塗らない目印）」「消す」のボタンで操作します。盤面画像の上側のヒントがX（列）、左側のヒントがY（行）のヒントです。\n4. 「完成判定」を押すと判定します。間違って塗ったマスがあると、その数だけ知らされます（場所は秘密です）。\n\n## 記録\nクリアタイムがサイズごとのベスト記録として残ります。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "highlow";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("highlow")).unwrap()), (("name").to_string(), serde_json::to_value(&("ハイ＆ロー")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("次のカードが高いか低いかを当て続ける、ソロのストリーク勝負。賭けなし・記録のみ。")).unwrap()), (("players").to_string(), serde_json::to_value(&("1人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約1〜3分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\nトランプの山札から今のカードが提示されます。次のカードがそれより「高い」か「低い」かを予想し、当て続けるとストリーク（連続正解数）が伸びます。コインなどの賭けはなく、記録だけのゲームです。\n\n## 人数\n1人で遊びます。\n\n## 所要時間\n約1〜3分です。山札52枚を使い切るとクリア扱いで終了します。\n\n## 遊び方\n1. `/game` で「ハイ＆ロー」を選び、「募集する」を押します。\n2. 「⬆ 高い」「⬇ 低い」のボタンで次のカードを予想します。数字の大小は 2 が一番低く、J・Q・K・A の順に高くなり、A が一番高いものとして比べます（スートは関係ありません）。\n3. 「やめる」で途中で終了できます。\n\n## 勝敗条件\n- 外した時点で終了し、そのときの連続正解数が記録されます。\n- **同じ数字が出た場合は引き分け**です。その札が今のカードになり、連続正解数は維持されたまま、「続ける」か「ここでやめる」かをボタンで選べます（120 秒以内に選ばないと、ここでやめた扱いで終了します）。同点の札が山札の最後の 1 枚だった場合は、その場で終了します。\n\n## 記録\nベストストリークが自分のゲーム記録に残ります。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "justone";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("justone")).unwrap()), (("name").to_string(), serde_json::to_value(&("ひとことヒント")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("ヒントが他の人と被ると消えてしまう、協力ワードゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("3〜8人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(3)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(8)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約5分（5ラウンド）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n回答者1人以外がお題を見て、それぞれ「1単語だけ」のヒントを出します。ただし他の人と完全に同じヒントは、回答者に見せる前に消えてしまいます。残ったヒントだけで回答者がお題を当てれば成功です。\n\n## 人数\n3〜8人で遊べます。\n\n## 所要時間\n5ラウンドで約5分です。\n\n## 遊び方\n1. `/game` で「ひとことヒント」を選び、「募集する」を押します。\n2. 参加者は「参加する」を押します。ホストが「開始する」を押すか、60秒たつと始まります（3名未満だと開始できません）。\n3. 回答者以外の人は「お題を見る」で自分だけにお題を確認し、「ヒントを出す」から1単語のヒントを入力します（60秒以内）。\n4. ヒントが出そろうと、重複したヒントが消えた状態で回答者に公開されます。回答者は「回答する」から答えを入力します。\n5. 5ラウンドで何問当てられたかがチームの成績です。回答者はラウンドごとに入れ替わります。\n\n## 記録\nセッションの成功数が、参加者全員のゲーム記録に残ります（ベスト成功数）。\n\n## 注意\n- ヒントの重複判定は、表記をそろえたうえでの完全一致のみです（同義語は消えません）。\n- 賞金などのコイン要素はありません。\n- 再起動をまたいだ復旧には対応していません。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "ito";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("ito")).unwrap()), (("name").to_string(), serde_json::to_value(&("たとえナンバー")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("数字を言葉で例え合い、小さい順に出していく協力ゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("2〜10人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(10)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約5分（テーマ3本）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n各自に 1〜100 の数字が1つだけ配られます（自分にしか見えません）。数字そのものは言わず、テーマに沿って「自分の数字の大きさ」をモノやコトに例えて話し合い、全員で小さいと思う人から順にカードを出します。全て昇順に出せたら成功です。\n\n## 人数\n2〜10人で遊べます。\n\n## 所要時間\nテーマ3本で約5分です。\n\n## 遊び方\n1. `/game` で「たとえナンバー」を選び、「募集する」を押します。\n2. 参加者は「参加する」を押します。ホストが「開始する」を押すか、60秒たつと始まります（2名未満だと開始できません）。\n3. テーマが発表されたら「数字を見る」で自分の数字を本人だけ確認します。\n4. チャットで自由に例え合って話し合い、小さいと思う人から「カードを出す」を押します。出された数字はその場で公開されます。\n5. 全員が出し終わった時点で昇順になっていれば成功です。テーマ3本の成功数が成績になります。\n\n## 記録\n成功したテーマ数が、参加者全員のゲーム記録に残ります。\n\n## 注意\n- 数字そのものをチャットに書くのは反則です（例えで伝えてください）。判定は出された順番だけで行います。\n- 賞金などのコイン要素はありません。\n- 再起動をまたいだ復旧には対応していません。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "insider";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("insider")).unwrap()), (("name").to_string(), serde_json::to_value(&("潜入者")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("お題を知っている潜入者を、質問と投票で探す正体隠匿ゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("4〜8人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(4)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(8)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約5分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\nマスター1人だけがお題を知っていて、みんなの質問に「はい/いいえ/関係ない」で答えます。しかし参加者の中に1人、最初からお題を知っている「潜入者」が紛れています。お題を当てたあと、投票で潜入者を当てれば市民の勝ちです。\n\n## 人数\n4〜8人で遊べます。\n\n## 所要時間\n約5分です。\n\n## 遊び方\n1. `/game` で「潜入者」を選び、「募集する」を押します。\n2. 参加者は「参加する」を押します。ホストが「開始する」を押すか、60秒たつと始まります（4名未満だと開始できません）。\n3. マスターと潜入者にだけ、お題が本人限定で届きます（「役職を見る」ボタン）。\n4. 市民と潜入者はチャットで自由に質問し、マスターはパネルのボタンで回答します。回答は40回までです。\n5. お題が分かった人は「お題を当てる」から答えを入力します。当たると投票フェーズに進みます。\n6. 全員がセレクトで潜入者だと思う人を選びます（マスターには投票できません）。潜入者を指せば市民、 外せば（同票も）潜入者の勝ちです。\n\n## 記録\n勝った陣営の全員が、サーバーランキングに記録されます。\n\n## 注意\n- 回答回数を使い切ってもお題が出なかった場合は、潜入者の勝ちです。\n- 賞金などのコイン要素はありません。\n- 再起動をまたいだ復旧には対応していません。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "gauge";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("gauge")).unwrap()), (("name").to_string(), serde_json::to_value(&("価値観ゲージ")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("軸の上の「正解の位置」をヒントで読み合う、チーム対戦の価値観ゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("4〜12人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(4)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(12)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約10分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n「冷たい⇔熱い」のような両極の軸の上に、正解の位置（中心）が隠されています。出題者だけが位置を見て、その場所にふさわしい例え（ヒント）を1つ出します。味方チームは議論して 0〜10 の目盛りで位置を予想し、近さで得点します。\n\n## 人数\n4〜12人で遊べます。参加者は2チームに分かれます。\n\n## 所要時間\n約10分です（先に10点に届いたチームの勝ち）。\n\n## 遊び方\n1. `/game` で「価値観ゲージ」を選び、「募集する」を押します。\n2. 参加者は「参加する」を押します。ホストが「開始する」を押すか、60秒たつと始まります（4名未満だと開始できません）。チームは参加順に交互に割り振られます。\n3. 出題者は「ターゲットを見る」で自分だけに中心位置を確認し、「ヒントを出す」から例えを入力します。\n4. 味方チームはチャットで議論し、代表して誰かが目盛りボタンで予想を決めます。\n5. 中心が公開され、一致=4点・±1=3点・±2=2点が入ります。一致でなかった場合、相手チームは「中心は予想より左か右か」を当てることで +1点の機会があります。\n\n## 記録\n勝ったチームの全員が、サーバーランキングに記録されます（引き分けは記録されません）。\n\n## 注意\n- 目盛りは 0〜10 の11段階です。中心は端（0・1・9・10）には来ません。\n- 賞金などのコイン要素はありません。\n- 再起動をまたいだ復旧には対応していません。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "ruins";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("ruins")).unwrap()), (("name").to_string(), serde_json::to_value(&("アゴ遺跡の秘宝")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("進むか帰るかを全員同時に選ぶ、欲と恐怖のチキンレース。")).unwrap()), (("players").to_string(), serde_json::to_value(&("3〜8人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(3)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(8)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約10分（5ラウンド）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n探検隊全員で遺跡を進みます。カードをめくるたび、宝石は中にいる全員で山分け（端数は道に残ります）。同じ危険が2回出るとバーストし、中にいる全員のそのラウンドの宝石が消えます。各カードのあと、全員が秘密裏に「進む/帰る」を選びます。\n\n## 人数\n3〜8人で遊べます。\n\n## 所要時間\n5ラウンドで約10分です。\n\n## 遊び方\n1. `/game` で「アゴ遺跡の秘宝」を選び、「募集する」を押します。\n2. 参加者は「参加する」を押します。ホストが「開始する」を押すか、60秒たつと始まります（3名未満だと開始できません）。\n3. カードが公開されたら、30秒以内に「進む/帰る」を押します（押さなかった場合は「帰る」扱いです）。\n4. 帰る人は持っている宝石を確定し、道に残った端数を帰る人で分けます。1人だけで帰った場合は、道にある秘宝も全部もらえます。\n5. 5ラウンド終わった時点で、確定した宝石が一番多い人の勝ちです。\n\n## 記録\n勝者（同点は全員）が、サーバーランキングに記録されます。\n\n## 注意\n- バーストした危険カードは、残りのラウンドでも1枚少なくなります。\n- ここでの宝石はゲーム内だけの得点で、コインとは関係ありません。\n- 再起動をまたいだ復旧には対応していません。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "hanabi";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("hanabi")).unwrap()), (("name").to_string(), serde_json::to_value(&("花火大会")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("自分の手札だけ見えない、ヒントで助け合う協力カードゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("2〜5人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(5)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約15分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n5色の花火を 1→5 の順に打ち上げる協力ゲームです。自分の手札は自分だけ見えず、他の人の手札は全員に見えています。ヒントで情報を伝え合い、ミス3回までにどれだけ完成させられるかを目指します。\n\n## 人数\n2〜5人で遊べます。\n\n## 所要時間\n約15分です。\n\n## 遊び方\n1. `/game` で「花火大会」を選び、「募集する」を押します。\n2. 参加者は「参加する」を押します。ホストが「開始する」を押すか、60秒たつと始まります（2名未満だと開始できません）。\n3. 共有パネルには場の状況と他の人の手札が出ます。「盤面を見る」を押すと、自分にだけ「自分がヒントで知っている情報」と全員の手札が本人用に表示されます。\n4. 手番では「カードを出す（位置を選ぶ）」「捨てる（位置を選ぶ）」「ヒントを出す（相手と色/数字を選ぶ）」のいずれかを行います。ヒントはトークン制（最大8）で、捨てると1つ回復します。\n5. 出したカードがその色の次の数字なら成功、違えばミス（導火線-1）です。5のカードを完成させるとヒントが1つ戻ります。\n6. 山札が尽きたら全員あと1手ずつで終了です。完成した数字の合計がチームのスコア（満点25）です。\n\n## 記録\n完成スコアが、参加者全員のゲーム記録に残ります（ベストスコア）。\n\n## 注意\n- ヒントで分かるのは「どのカードがその色/数字か」だけです。「〜ではない」という情報は記録されません。\n- 賞金などのコイン要素はありません。\n- 再起動をまたいだ復旧には対応していません。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "hoshi";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("hoshi")).unwrap()), (("name").to_string(), serde_json::to_value(&("星か爆弾か")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("伏せたディスクをめくる度胸と読みの、ブラフ＆競りゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("3〜6人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(3)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(6)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約10分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n各自が星3枚・爆弾1枚のディスクを持ち、順番に自分の前へ1枚ずつ伏せて置いていきます。置く代わりに「◯枚めくれる」と挑戦を宣言すると競りが始まり、最高宣言者がディスクをめくります。全部星なら成功、爆弾を踏んだら失敗です。\n\n## 人数\n3〜6人で遊べます。\n\n## 所要時間\n約10分です。\n\n## 遊び方\n1. `/game` で「星か爆弾か」を選び、「募集する」を押します。\n2. 参加者は「参加する」を押します。ホストが「開始する」を押すか、60秒たつと始まります（3名未満だと開始できません）。\n3. 手番では「星を置く/爆弾を置く」（中身は他の人には分かりません）か、自分の山が1枚以上あれば「挑戦する」で競りを開始します。\n4. 競りでは「+1で競る」か「パス」を選びます。残った最高宣言者が、まず自分の山から、次に好きな相手の山を選んでめくっていきます。\n5. 宣言数ぶん全部星なら成功（マット1枚）。爆弾なら失敗し、自分のディスクをランダムに1枚失います（全て失うと脱落）。\n6. 2回成功した人（または最後の1人）の勝ちです。\n\n## 記録\n勝者が、サーバーランキングに記録されます。\n\n## 注意\n- 失敗で失うディスクがランダムなのは、このゲームの仕様です。\n- 賞金などのコイン要素はありません。\n- 再起動をまたいだ復旧には対応していません。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "liequiz";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("liequiz")).unwrap()), (("name").to_string(), serde_json::to_value(&("うそ答えクイズ")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("本物そっくりの嘘の答えを作って騙し合うクイズゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("3〜8人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(3)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(8)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約8分（5ラウンド）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n本当の答えのあるトリビアが出題されます。各自が「本物っぽい嘘の答え」を書き、本物と全員の嘘を混ぜた選択肢から「本物だと思うもの」に投票します。知識ではなく、文章力と読みの勝負です。\n\n## 人数\n3〜8人で遊べます。\n\n## 所要時間\n5ラウンドで約8分です。\n\n## 遊び方\n1. `/game` で「うそ答えクイズ」を選び、「募集する」を押します。\n2. 参加者は「参加する」を押します。ホストが「開始する」を押すか、60秒たつと始まります（3名未満だと開始できません）。\n3. お題が出たら「嘘を書く」から嘘の答えを入力します（45秒以内）。本物と一致する答えは書き直しになります。\n4. 出そろうか時間切れになると選択肢が公開されます。「本物だと思う答え」で投票します（自分の嘘には投票できません）。未提出の人も投票には参加できます。\n5. 本物を選ぶと +2点、自分の嘘が1人に選ばれるごとに +1点です。5ラウンドの合計点で勝敗が決まります。\n\n## 記録\n最上位の人（同点は全員）が、サーバーランキングに記録されます。\n\n## 注意\n- 賞金などのコイン要素はありません。\n- 再起動をまたいだ復旧には対応していません。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "cipher";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("cipher")).unwrap()), (("name").to_string(), serde_json::to_value(&("暗号バトル")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("合言葉へのヒントで暗号を伝え合う、2チーム対抗の言葉の暗号戦。")).unwrap()), (("players").to_string(), serde_json::to_value(&("4〜8人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(4)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(8)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約20分（最大8ラウンド）")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n2チーム対抗の暗号戦です。各チームは自分たちだけが知る4つの合言葉（番号1〜4）を持ちます。暗号担当は3つの数字の並び（コード）を伝えるため、各数字の合言葉を連想させるヒントを3つ出します。相手チームは過去のヒントの履歴から合言葉を推理してコードの傍受を狙います。\n\n## 人数\n4〜8人で遊べます（参加順に2チームへ分かれます）。\n\n## 所要時間\n最大8ラウンドで約20分です。\n\n## 遊び方\n1. `/game` で「暗号バトル」を選び、「募集する」を押します。\n2. 参加者は「参加する」を押します。ホストが「開始する」を押すか、60秒たつと始まります（4名未満だと開始できません）。\n3. 「自チームの合言葉」で自分のチームの合言葉を確認します（相手には見えません）。\n4. 暗号担当は「暗号を作る」からコードを確認し、ヒントを3つ入力します。両チームのヒントが出そろうと回答フェーズです。\n5. 2ラウンド目以降は「傍受コードを選ぶ」で相手のコードを当てにいき、「解読コードを選ぶ」で自チームのコードを回答します。チームの誰か1人が回答すれば確定します。\n6. 自チームの解読失敗が2回、または相手に2回傍受されると負けです。8ラウンド終わった場合は「傍受数−失敗数」の多いチームの勝ちです。\n\n## 記録\n勝ちチームの全員が、サーバーランキングに記録されます。\n\n## 注意\n- ヒントは全て公開され、ラウンドを越えて蓄積します。安易なヒントは終盤に読み切られます。\n- 賞金などのコイン要素はありません。\n- 再起動をまたいだ復旧には対応していません。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "wirecut";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("wirecut")).unwrap()), (("name").to_string(), serde_json::to_value(&("爆弾処理班")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("数字ワイヤーを推理でカットしていく、全員協力の論理ゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("2〜5人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(5)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約15分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n全員協力の推理ゲームです。数字ワイヤー（1〜12・各4枚）と赤ワイヤー（爆弾）が全員に配られます。各人のタイルは数字の小さい順に並んでいて、自分のタイルだけが見えます（赤ワイヤーの位置は誰にも分かりません）。互いのタイルの数字を推理し、同じ数字同士をカットしていきます。\n\n## 人数\n2〜5人で遊べます。\n\n## 所要時間\n約15分です。\n\n## 遊び方\n1. `/game` で「爆弾処理班」を選び、「募集する」を押します。\n2. 参加者は「参加する」を押します。ホストが「開始する」を押すか、60秒たつと始まります（2名未満だと開始できません）。\n3. 進行は盤面画像で表示されます: 全員のラックが「位置番号つきのタイル」で並び、カット済みタイルは数字が見え、未カットのタイルには公開済みの情報（偶=偶数／奇=奇数／赤=赤ワイヤー／≠数字=その数字ではない、というメモ）が書かれます。他人のタイルの本当の数字は画像にも出ません。\n4. 「自分のタイル」で自分のタイルを確認します。手番では「カット宣言」を選び、相手・位置・数字を指定します。自分の同じ数字のタイルと対でカットできれば成功です。\n5. 宣言が外れるとミスになり、ヒューズが1つ減ります（その位置が「その数字ではない」ことは公開されます）。\n6. 宣言の代わりに「情報トークン」（1人2個まで）を使うと、相手のタイル1枚の偶奇（または赤ワイヤーかどうか）を公開できます。\n7. 赤ワイヤーを宣言で触るか、ヒューズが尽きたら失敗。数字ワイヤーを全部カットできれば成功です。\n\n## 記録\n挑戦回数とクリア回数が、参加者全員の個人記録に残ります。\n\n## 注意\n- 賞金などのコイン要素はありません。\n- 再起動をまたいだ復旧には対応していません。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "liardice";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("liardice")).unwrap()), (("name").to_string(), serde_json::to_value(&("ライアーズダイス")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("ダイスの合計を読み合う、伝統的なブラフゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("2〜6人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(6)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約10分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n各自がダイス5個を伏せて振り、場全体の出目を読み合う伝統的なブラフゲームです。手番の人は「場全体で（値）の目が（個数）個ある」と宣言し、次の人は宣言を上げるか「嘘だ！」で判定に持ち込みます。\n\n## 人数\n2〜6人で遊べます。\n\n## 所要時間\n約10分です。\n\n## 遊び方\n1. `/game` で「ライアーズダイス」を選び、「募集する」を押します。\n2. 参加者は「参加する」を押します。ホストが「開始する」を押すか、60秒たつと始まります（2名未満だと開始できません）。\n3. 「自分のダイス」で自分の出目を確認します。手番では個数と値を選んで「宣言する」か、前の宣言に「嘘だ！」を押します。\n4. 宣言を上げるルール: 個数を増やす／個数同じで値を上げる／値1に移るときは個数が半分（切り上げ）以上／値1から戻るときは個数が2倍＋1以上。\n5. 1の目はワイルドで、宣言した値として数えます（値1の宣言では1だけを数えます）。\n6. 判定で宣言が本当なら指摘者が、嘘なら宣言者がダイスを1個失います。ダイスを全て失うと脱落し、最後に残った1人の勝ちです。\n\n## 記録\n勝者が、サーバーランキングに記録されます。\n\n## 注意\n- 賞金などのコイン要素はありません。\n- 再起動をまたいだ復旧には対応していません。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "mendou";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("mendou")).unwrap()), (("name").to_string(), serde_json::to_value(&("めんどうパス")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("「これは残業だよ」——めんどうな用事カードを嘘で押し付け合うゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("2〜6人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(6)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約5分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\nめんどうな用事カード（8種×各4枚のうち、1人5枚ずつ配った分）を嘘の宣言で押し付け合うブラフゲームです。手番の人は手札1枚を裏向きで相手に渡し、「これは『○○』だ」と宣言します（嘘でもかまいません）。渡された人は、宣言の真偽を当てて引き取るか、中身を自分だけ見て別の人に回すか選べます。進行は1つのメッセージが更新され続ける形で表示され、判定結果もその中に「直近の判定」として残ります。\n\n## 人数\n2〜6人で遊べます。\n\n## 所要時間\n約5分です。\n\n## 遊び方\n1. `/game` で「めんどうパス」を選び、「募集する」を押します。\n2. 参加者は「参加する」を押します。ホストが「開始する」を押すか、60秒たつと始まります（2名未満だと開始できません）。カードは1人5枚ずつ配られ、残りのカードはそのゲームでは使いません。\n3. 開始者は「カードを渡す」で、出すカード・渡す相手・宣言する用事を選びます。自分の手札は「手札を見る」で確認できます。\n4. 渡された人は「中身を見る」でカードを自分だけ確認でき、「本当だと思う」「嘘だと思う」で引き取り判定、「回す」で別の人に宣言し直して渡せます。全員が一度持ったカードは回せず、引き取るしかありません。\n5. 判定で当てれば渡した人が、外せば自分がカードを引き取り、表向きで自分の前に置きます。引き取った人が次の開始者です。\n6. 同じ用事が4枚自分の前に溜まった人の負けです。開始時に手札が無い人も負けになります。負けた人以外は全員勝ちです。\n\n## 記録\n勝者（負けた人以外の全員）が、サーバーランキングに記録されます。\n\n## 注意\n- 賞金などのコイン要素はありません。\n- 再起動をまたいだ復旧には対応していません。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "yotsuba";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("yotsuba")).unwrap()), (("name").to_string(), serde_json::to_value(&("よつば合わせ")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("単語ペアへのヒントを捻り、シャッフルされたカードの配置を当てる協力ワードゲーム。")).unwrap()), (("players").to_string(), serde_json::to_value(&("3〜6人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(3)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(6)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約15分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n全員協力のワードゲームです。各プレイヤーは単語が4つ（上・右・下・左）並んだカードを受け取り、隣り合う2語ずつ4ペアについて共通ヒントを1語ずつ書きます。その後、全員のカードをシャッフルしてダミー1枚を加え、ヒントを頼りに「どのカードが・どの向きで」入るかを皆で当て直します。\n\n## 人数\n3〜6人で遊べます。\n\n## 所要時間\n約15分です。\n\n## 遊び方\n1. `/game` で「よつば合わせ」を選び、「募集する」を押します。\n2. 参加者は「参加する」を押します。ホストが「開始する」を押すか、60秒たつと始まります（3名未満だと開始できません）。\n3. 「自分のカード」で自分の単語配置を確認し、「ヒントを書く」から4ペア分のヒントを入力します。\n4. ヒントが出そろうと配置フェーズです。ヒント盤が順番に表示されるので、出題者以外の人が「カードを置く」で候補カードと向き（回転）を選んで配置します（盤ごとに最初に置いた人の回答が採用されます）。\n5. 正しいカード・正しい向きで合った単語の数が、その盤の得点です。全盤の合計がチームスコアになります。\n\n## 記録\nチームスコアが、参加者全員の個人記録（ベストスコア）に残ります。\n\n## 注意\n- 賞金などのコイン要素はありません。\n- 再起動をまたいだ復旧には対応していません。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "nyokki";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("nyokki")).unwrap()), (("name").to_string(), serde_json::to_value(&("にょっきゲーム")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("「たけのこニョッキ」の読み合いゲーム。順番なしで、タイミングを見て番号をチャットで宣言する。")).unwrap()), (("players").to_string(), serde_json::to_value(&("2〜8人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(2)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(8)).unwrap()), (("duration").to_string(), serde_json::to_value(&("約5分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\n元ネタは定番レクリエーション「たけのこニョッキ」です。順番は決まっていません。各プレイヤーが自分のタイミングで次の番号を宣言し、誰とも被らずに宣言できたら勝ち抜けです。\n\n## 人数\n2〜8人で遊べます。ホストは募集のときにCPUを追加できます（CPUもチャットに実際に発言して宣言します）。\n\n## 所要時間\n約5分です（最大10ラウンド）。\n\n## 遊び方\n1. `/game` で「にょっきゲーム」を選び、「募集する」を押します。\n2. 参加者は「参加する」を押します。ホストは「CPUを追加」でCPUを足せます。ホストが「開始する」を押すか、60秒たつと始まります（合計2名未満だと開始できません）。\n3. ラウンドが始まったら、掛け声に続いて「次の番号」が表示されます。宣言したい人は、対戦しているチャンネルで **「1ニョッキ！」のように数字＋ニョッキと発言** してください（ボタンではありません）。発言の全文が宣言の形に一致したときだけ、宣言として扱われます。\n4. 最初に正しく宣言した人には🌱が付き、2秒以内にもう1人が同じ番号を宣言すると「カブり」で両者とも1アウトになり、そのラウンドは終わります。2秒過ぎれば最初の人が勝ち抜け、次の番号に進みます。\n5. 10秒間誰も宣言しなければ1回だけ延長され、それでも無ければアウト無しでラウンドが終わります。\n\n## ルール\n- **勝ち抜け**: 対象の番号を、誰とも被らずに宣言する\n- **カブり**: 最初の宣言から2秒以内に同じ番号をもう1人が宣言すると、両者1アウトでラウンド終了\n- **番号違い**: 対象でない番号を宣言すると1アウトを取り、そのラウンドは退場（ラウンドは続きます）\n- **最後の1人**: 勝ち抜けが進んで未宣言が1人だけ残ると、その人が1アウトを取ってラウンド終了\n- **脱落と優勝**: アウトが3つで脱落です。最後の1人が優勝。全員が同時に脱落条件に達したら引き分け、10ラウンドで決着しなければアウトの少ない人の勝ち（同数なら共同優勝）です\n\n## 注意\n- 宣言は対戦チャンネルでの発言でのみ受け付けます。他のチャンネルの発言や、参加していない人の発言は無視されます。\n- 賞金などのコイン要素はありません。\n- 再起動をまたいだ復旧には対応していません。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
        {
            let __k = "trpg";
            let __v = serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("trpg")).unwrap()), (("name").to_string(), serde_json::to_value(&("AI TRPG")).unwrap()), (("category").to_string(), serde_json::to_value(&("game")).unwrap()), (("summary").to_string(), serde_json::to_value(&("AIがゲームマスターを務めるTRPG。キャラクターを作り、自由に行動を宣言して、ダイス判定で物語を進める。")).unwrap()), (("players").to_string(), serde_json::to_value(&("1〜4人")).unwrap()), (("min_players").to_string(), serde_json::to_value(&(1)).unwrap()), (("max_players").to_string(), serde_json::to_value(&(4)).unwrap()), (("duration").to_string(), serde_json::to_value(&("60〜90分")).unwrap()), (("commands").to_string(), serde_json::to_value(&(vec![serde_json::Value::String(("/game").to_string())])).unwrap()), (("guide").to_string(), serde_json::to_value(&("## 概要\nAIがゲームマスター（GM）を務めるTRPGです。判定はダイス100面（d100）で、技能値以下を出せば成功という技能％型のルールを使います。テーマは現代ミステリ・現代ホラー・ファンタジー冒険から選べます。\n\n## 人数\n1〜4人で遊べます。参加にはテーマごとのキャラクターが必要です。\n\n## 所要時間\n60〜90分が目安です。宣言を考える時間も含めた、ゆったりした進行です。\n\n## 遊び方\n1. `/game` で「AI TRPG」を選び、「募集する」を押します。\n2. ホストがテーマを選び、参加者は「参加する」を押します。キャラクターが無い人は、職業と興味技能を選んでその場で作成します（能力値はダイスで決まります）。\n3. ホストが「開始する」を押すと、専用スレッドが立ち、シナリオの導入とハンドアウトが表示されます。\n4. 行動や発言はスレッドにそのまま書いてください。キャラ外の発言は行頭に `//` を付けます。全員の宣言が揃ったら「GM進行」を押すと、GMがまとめて結果を語ります。\n5. GMから判定を求められた人は「判定を振る」を押して自分でダイスを振ります。出目と成功・失敗は自動で確定し、次のGM進行で結果に応じた描写が返ります。\n6. シナリオの結末に到達するとエピローグが表示されて終了します。キャラクターは保存され、次のセッションにも連れて行けます。\n\n## コマンド\n- `/game`: パーティーゲームの入口\n")).unwrap())].into_iter().collect());
            if let Some(__m) = __global_GAME_GUIDES().lock().unwrap().as_object_mut() {
                __m.insert(__k.to_string(), __v);
            } else {
                __xlate_raise(
                    "TypeError",
                    "object does not support item assignment".to_string(),
                );
            }
        }
    })) {
        if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
            if __e.msg.is_empty() {
                eprintln!("{}", __e.kind);
            } else {
                eprintln!("{}: {}", __e.kind, __e.msg);
            }
            std::process::exit(1);
        }
        std::panic::resume_unwind(__payload);
    }
}
