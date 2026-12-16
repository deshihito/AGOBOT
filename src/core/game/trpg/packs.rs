//! AI TRPG のテーマパック（世界観の差分）と、パックごとの公式シナリオ台本。
//!
//! コアシステム（system.py）は全テーマ共通。パックは職業・技能差分・任意
//! ルール・語り口だけを持ち、追加はこのファイルへのデータ追加で完結する。
//! 各パックには手書きの公式シナリオを1本ずつ同梱し、AI 生成が使えない
//! 場合のフォールバック台本も兼ねる。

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
    std::panic::panic_any(__XlateExc { kind: kind.to_string(), msg })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => Some("UnicodeError"),
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded" | "LoginFailure" | "ConnectionClosed" | "PrivilegedIntentsRequired" | "InvalidData" => Some("ClientException"),
        "ExtensionFailed" | "ExtensionNotFound" | "NoEntryPointError" | "ExtensionAlreadyLoaded" | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => Some("ClientError"),
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError" | "ConnectionAbortedError" | "ConnectionRefusedError" | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning"
        | "Error" => Some("Exception"),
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
        let target_norm = if target == "IOError" || target == "EnvironmentError" { "OSError" } else { target };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" { "OSError" } else { cur };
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

pub fn __data_PACKS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| serde_json::Value::Object(vec![(("modern_mystery").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("modern_mystery")).unwrap()), (("name").to_string(), serde_json::to_value(&("現代ミステリ")).unwrap()), (("tone").to_string(), serde_json::to_value(&("現代日本の街を舞台にした推理もの。語りは端正に、手がかりの提示を丁寧に。")).unwrap()), (("mental").to_string(), serde_json::to_value(&(false)).unwrap()), (("occupations").to_string(), (serde_json::Value::Object(vec![(("探偵").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("観察").to_string()), serde_json::Value::String(("聞き耳").to_string()), serde_json::Value::String(("嘘を見抜く").to_string()), serde_json::Value::String(("説得").to_string()), serde_json::Value::String(("追跡").to_string())]))).unwrap()), (("記者").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("聞き耳").to_string()), serde_json::Value::String(("説得").to_string()), serde_json::Value::String(("交渉").to_string()), serde_json::Value::String(("観察").to_string()), serde_json::Value::String(("電子機器").to_string())]))).unwrap()), (("警察官").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("威圧").to_string()), serde_json::Value::String(("観察").to_string()), serde_json::Value::String(("近接戦闘").to_string()), serde_json::Value::String(("射撃").to_string()), serde_json::Value::String(("運転").to_string())]))).unwrap()), (("医師").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("医学").to_string()), serde_json::Value::String(("応急手当").to_string()), serde_json::Value::String(("学問").to_string()), serde_json::Value::String(("観察").to_string())]))).unwrap()), (("エンジニア").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("電子機器").to_string()), serde_json::Value::String(("機械修理").to_string()), serde_json::Value::String(("学問").to_string()), serde_json::Value::String(("鍵開け").to_string())]))).unwrap()), (("学生").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("学問").to_string()), serde_json::Value::String(("第六感").to_string()), serde_json::Value::String(("運動").to_string()), serde_json::Value::String(("交渉").to_string())]))).unwrap())].into_iter().collect())).clone()), (("extra_skills").to_string(), (serde_json::Value::Object(vec![].into_iter().collect())).clone()), (("remove_skills").to_string(), serde_json::to_value(&(serde_json::Value::Array(Vec::new()))).unwrap()), (("starting_items").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("スマートフォン").to_string()), serde_json::Value::String(("メモ帳").to_string())]))).unwrap()), (("scenario").to_string(), (serde_json::Value::Object(vec![(("title").to_string(), serde_json::to_value(&("消えた依頼人")).unwrap()), (("premise").to_string(), serde_json::to_value(&("探偵事務所に奇妙な依頼が届いた翌日、依頼人が行方不明になった。最後に目撃されたのは駅前の古い喫茶店。手がかりを集め、依頼人の行方を突き止めるのが目的。")).unwrap()), (("handout").to_string(), serde_json::to_value(&("依頼文には『明日の同じ時刻、この店で待つ』とだけ書かれていた。差出人の名前はない。")).unwrap()), (("locations").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("喫茶店ルナ").to_string()), serde_json::Value::String(("駅前の交番").to_string()), serde_json::Value::String(("依頼人のアパート").to_string()), serde_json::Value::String(("川沿いの倉庫").to_string())]))).unwrap()), (("npcs").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("喫茶店のマスター")).unwrap()), (("personality").to_string(), serde_json::to_value(&("穏やかだが人の顔をよく覚えている")).unwrap()), (("knows").to_string(), serde_json::to_value(&("依頼人が常連だったこと、昨夜は誰かと待ち合わせていたこと")).unwrap()), (("secret").to_string(), serde_json::to_value(&("依頼人が置いていった封筒を預かっている")).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("駅員")).unwrap()), (("personality").to_string(), serde_json::to_value(&("事務的だが噂好き")).unwrap()), (("knows").to_string(), serde_json::to_value(&("昨夜の終電前に依頼人らしき人物が北口へ向かったこと")).unwrap()), (("secret").to_string(), serde_json::to_value(&("")).unwrap())].into_iter().collect())]))).unwrap()), (("clues").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("envelope")).unwrap()), (("text").to_string(), serde_json::to_value(&("マスターが預かる封筒には、倉庫の住所と鍵が入っていた")).unwrap()), (("gate").to_string(), serde_json::to_value(&("マスターの信頼を得るか観察に成功する")).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("camera")).unwrap()), (("text").to_string(), serde_json::to_value(&("交番の防犯カメラには、依頼人が倉庫方面の車に乗る映像が残っていた")).unwrap()), (("gate").to_string(), serde_json::to_value(&("交渉か警察官の職業で確認する")).unwrap())].into_iter().collect())]))).unwrap()), (("endings").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("倉庫で依頼人を見つけ出し、事情を聞いて解決する").to_string()), serde_json::Value::String(("手がかりを集めきれず、事件は迷宮入りに近づく").to_string())]))).unwrap())].into_iter().collect())).clone())].into_iter().collect())).clone()), (("modern_horror").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("modern_horror")).unwrap()), (("name").to_string(), serde_json::to_value(&("現代ホラー")).unwrap()), (("tone").to_string(), serde_json::to_value(&("現代日本の日常に忍び寄る怪異。語りは静かに不穏に、説明しすぎない。")).unwrap()), (("mental").to_string(), serde_json::to_value(&(true)).unwrap()), (("occupations").to_string(), (serde_json::Value::Object(vec![(("オカルト研究家").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("学問").to_string()), serde_json::Value::String(("第六感").to_string()), serde_json::Value::String(("観察").to_string()), serde_json::Value::String(("聞き耳").to_string())]))).unwrap()), (("動画配信者").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("交渉").to_string()), serde_json::Value::String(("電子機器").to_string()), serde_json::Value::String(("運動").to_string()), serde_json::Value::String(("第六感").to_string())]))).unwrap()), (("神社の跡取り").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("学問").to_string()), serde_json::Value::String(("第六感").to_string()), serde_json::Value::String(("応急手当").to_string()), serde_json::Value::String(("説得").to_string())]))).unwrap()), (("看護師").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("医学").to_string()), serde_json::Value::String(("応急手当").to_string()), serde_json::Value::String(("観察").to_string()), serde_json::Value::String(("説得").to_string())]))).unwrap()), (("サラリーマン").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("交渉").to_string()), serde_json::Value::String(("運転").to_string()), serde_json::Value::String(("威圧").to_string()), serde_json::Value::String(("電子機器").to_string())]))).unwrap()), (("高校生").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("運動").to_string()), serde_json::Value::String(("隠れる").to_string()), serde_json::Value::String(("第六感").to_string()), serde_json::Value::String(("聞き耳").to_string())]))).unwrap())].into_iter().collect())).clone()), (("extra_skills").to_string(), (serde_json::Value::Object(vec![].into_iter().collect())).clone()), (("remove_skills").to_string(), serde_json::to_value(&(serde_json::Value::Array(Vec::new()))).unwrap()), (("starting_items").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("スマートフォン").to_string()), serde_json::Value::String(("懐中電灯").to_string())]))).unwrap()), (("scenario").to_string(), (serde_json::Value::Object(vec![(("title").to_string(), serde_json::to_value(&("夜の校舎の噂")).unwrap()), (("premise").to_string(), serde_json::to_value(&("深夜の旧校舎で撮影するはずだった動画配信の相方が、短いメッセージを残して連絡が途絶えた。旧校舎に入り、相方を探し出すのが目的。夜が明ける前に戻らなければならない。")).unwrap()), (("handout").to_string(), serde_json::to_value(&("最後のメッセージは『かぞえるな』という三文字だけだった。")).unwrap()), (("locations").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("旧校舎の昇降口").to_string()), serde_json::Value::String(("音楽室").to_string()), serde_json::Value::String(("理科準備室").to_string()), serde_json::Value::String(("屋上への階段").to_string())]))).unwrap()), (("npcs").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("警備員")).unwrap()), (("personality").to_string(), serde_json::to_value(&("気だるげだが旧校舎の噂には顔を曇らせる")).unwrap()), (("knows").to_string(), serde_json::to_value(&("旧校舎では数を数える声が聞こえるという噂")).unwrap()), (("secret").to_string(), serde_json::to_value(&("昔、旧校舎で転落事故があったこと")).unwrap())].into_iter().collect())]))).unwrap()), (("clues").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("count")).unwrap()), (("text").to_string(), serde_json::to_value(&("数える声は、人数を数えている。数え終わると何かが起きる")).unwrap()), (("gate").to_string(), serde_json::to_value(&("聞き耳か第六感に成功する")).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("accident")).unwrap()), (("text").to_string(), serde_json::to_value(&("事故の記録は理科準備室の古いファイルに残っている")).unwrap()), (("gate").to_string(), serde_json::to_value(&("理科準備室を調べる")).unwrap())].into_iter().collect())]))).unwrap()), (("endings").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("相方を見つけ、夜明け前に旧校舎を出る").to_string()), serde_json::Value::String(("数え終わる前に逃げ出せなかった者がいる").to_string())]))).unwrap())].into_iter().collect())).clone())].into_iter().collect())).clone()), (("fantasy").to_string(), (serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("fantasy")).unwrap()), (("name").to_string(), serde_json::to_value(&("ファンタジー冒険")).unwrap()), (("tone").to_string(), serde_json::to_value(&("剣と魔法の中世ファンタジー。語りは冒険譚らしく勇壮に。")).unwrap()), (("mental").to_string(), serde_json::to_value(&(false)).unwrap()), (("occupations").to_string(), (serde_json::Value::Object(vec![(("戦士").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("近接戦闘").to_string()), serde_json::Value::String(("威圧").to_string()), serde_json::Value::String(("運動").to_string()), serde_json::Value::String(("追跡").to_string())]))).unwrap()), (("魔術師").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("魔法").to_string()), serde_json::Value::String(("学問").to_string()), serde_json::Value::String(("第六感").to_string()), serde_json::Value::String(("観察").to_string())]))).unwrap()), (("盗賊").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("鍵開け").to_string()), serde_json::Value::String(("隠れる").to_string()), serde_json::Value::String(("運動").to_string()), serde_json::Value::String(("変装").to_string())]))).unwrap()), (("神官").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("応急手当").to_string()), serde_json::Value::String(("説得").to_string()), serde_json::Value::String(("学問").to_string()), serde_json::Value::String(("第六感").to_string())]))).unwrap()), (("狩人").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("追跡").to_string()), serde_json::Value::String(("射撃").to_string()), serde_json::Value::String(("生存").to_string()), serde_json::Value::String(("隠れる").to_string())]))).unwrap()), (("吟遊詩人").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("説得").to_string()), serde_json::Value::String(("交渉").to_string()), serde_json::Value::String(("嘘を見抜く").to_string()), serde_json::Value::String(("学問").to_string())]))).unwrap())].into_iter().collect())).clone()), (("extra_skills").to_string(), (serde_json::Value::Object(vec![(("魔法").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("知識・技術").to_string()), serde_json::to_value(&(5)).unwrap()]))).unwrap()), (("生存").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("身体・戦闘").to_string()), serde_json::to_value(&(10)).unwrap()]))).unwrap())].into_iter().collect())).clone()), (("remove_skills").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("電子機器").to_string()), serde_json::Value::String(("運転").to_string())]))).unwrap()), (("starting_items").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("たいまつ").to_string()), serde_json::Value::String(("保存食").to_string()), serde_json::Value::String(("ロープ").to_string())]))).unwrap()), (("scenario").to_string(), (serde_json::Value::Object(vec![(("title").to_string(), serde_json::to_value(&("沈黙の塔")).unwrap()), (("premise").to_string(), serde_json::to_value(&("辺境の村はずれに立つ塔から、三日前から灯りが消えた。塔に住む賢者に異変が起きたらしい。村長に頼まれ、塔を調べて賢者の安否を確かめるのが目的。")).unwrap()), (("handout").to_string(), serde_json::to_value(&("村長の話では、塔の周辺では最近、獣が寄りつかなくなっているという。")).unwrap()), (("locations").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("村の広場").to_string()), serde_json::Value::String(("塔の入口").to_string()), serde_json::Value::String(("塔の書庫").to_string()), serde_json::Value::String(("塔の最上階").to_string())]))).unwrap()), (("npcs").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("村長")).unwrap()), (("personality").to_string(), serde_json::to_value(&("心配性で早口")).unwrap()), (("knows").to_string(), serde_json::to_value(&("賢者が何かを研究していたこと")).unwrap()), (("secret").to_string(), serde_json::to_value(&("賢者から『塔に近づくな』と言われていたこと")).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("門番の青年")).unwrap()), (("personality").to_string(), serde_json::to_value(&("塔を怖がっている")).unwrap()), (("knows").to_string(), serde_json::to_value(&("昨夜、塔の窓に人影を見たこと")).unwrap()), (("secret").to_string(), serde_json::to_value(&("")).unwrap())].into_iter().collect())]))).unwrap()), (("clues").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("shadow")).unwrap()), (("text").to_string(), serde_json::to_value(&("窓の人影は賢者ではなく、塔に巣食う何かだった")).unwrap()), (("gate").to_string(), serde_json::to_value(&("観察か第六感に成功する")).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("id").to_string(), serde_json::to_value(&("research")).unwrap()), (("text").to_string(), serde_json::to_value(&("書庫の研究記録に、塔の下に眠る封印のことが書かれている")).unwrap()), (("gate").to_string(), serde_json::to_value(&("書庫を調べ学問に成功する")).unwrap())].into_iter().collect())]))).unwrap()), (("endings").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("賢者を助け出し、塔の異変を収める").to_string()), serde_json::Value::String(("封印が解けかけた塔から、辛くも生還する").to_string())]))).unwrap())].into_iter().collect())).clone())].into_iter().collect())).clone())].into_iter().collect()))
}

pub const PACK_ORDER: &[&str] = &["modern_mystery", "modern_horror", "fantasy"];

pub fn get_pack(pack_id: String) -> Value {
    { let __v = (__get(&__data_PACKS(), &pack_id)).clone(); if __truthy(&(__v)) { (__v).clone() } else { (__data_PACKS()).get(PACK_ORDER[((0) as i64) as usize]).unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", PACK_ORDER[((0) as i64) as usize]))).clone() } }
}

fn main() {}
