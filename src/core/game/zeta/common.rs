use std::collections::HashMap;

use std::path::PathBuf;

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
fn __xlate_slice_indices(
    __len: i64,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<usize> {
    let __step = __step.unwrap_or(1);
    if __step == 0 {
        __xlate_raise("ValueError", "slice step cannot be zero".to_string());
    }
    let (__lower, __upper) = if __step > 0 {
        (0i64, __len)
    } else {
        (-1i64, __len - 1)
    };
    let mut __start = match __lo {
        None => {
            if __step > 0 {
                __lower
            } else {
                __upper
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let __stop = match __hi {
        None => {
            if __step > 0 {
                __upper
            } else {
                __lower
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let mut __out = Vec::new();
    if __step > 0 {
        while __start < __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    } else {
        while __start > __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    }
    __out
}
fn __xlate_slice_vec<T: Clone>(
    __xs: &[T],
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<T> {
    __xlate_slice_indices(__xs.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __xs[__i].clone())
        .collect()
}
fn __xlate_slice_str(
    __s: impl AsRef<str>,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    __xlate_slice_indices(__chars.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __chars[__i])
        .collect()
}
#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
#[allow(dead_code)]
struct __XlateLogCapture {
    target: Option<String>,
    level: i64,
    records: Vec<(i64, String, String)>,
}
fn __xlate_log_captures() -> &'static std::sync::Mutex<Vec<__XlateLogCapture>> {
    static CAPTURES: std::sync::OnceLock<std::sync::Mutex<Vec<__XlateLogCapture>>> =
        std::sync::OnceLock::new();
    CAPTURES.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}
fn __xlate_log_capture_begin(__target: Option<String>, __level: i64) {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .push(__XlateLogCapture {
            target: __target,
            level: __level,
            records: Vec::new(),
        });
}
fn __xlate_log_capture_end() -> Vec<(i64, String, String)> {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .pop()
        .map(|__c| __c.records)
        .unwrap_or_default()
}
fn __xlate_log_level_name(__lvl: i64) -> String {
    match __lvl {
        10 => "DEBUG".to_string(),
        20 => "INFO".to_string(),
        30 => "WARNING".to_string(),
        40 => "ERROR".to_string(),
        50 => "CRITICAL".to_string(),
        _ => format!("Level {}", __lvl),
    }
}
impl __XlateLogger {
    fn new(name: impl AsRef<str>) -> Self {
        Self {
            name: name.as_ref().to_string(),
        }
    }
    fn set_level(&self, level: i64) {
        __xlate_logger_levels()
            .lock()
            .unwrap()
            .insert(self.name.clone(), level);
    }
    fn eff_level(&self) -> i64 {
        *__xlate_logger_levels()
            .lock()
            .unwrap()
            .get(&self.name)
            .unwrap_or(&30)
    }
    fn emit(&self, lvl: i64, msg: impl AsRef<str>) {
        // assertLogs capture: a matching capture replaces the
        // handler chain (propagate=False in CPython), so matching
        // records are recorded and not printed.
        let mut __captured = false;
        {
            let mut __caps = __xlate_log_captures().lock().unwrap();
            for __cap in __caps.iter_mut() {
                let __matches = match &__cap.target {
                    None => true,
                    Some(__t) => &self.name == __t || self.name.starts_with(&format!("{}.", __t)),
                };
                if __matches {
                    __captured = true;
                    if lvl >= __cap.level {
                        __cap
                            .records
                            .push((lvl, self.name.clone(), msg.as_ref().to_string()));
                    }
                }
            }
        }
        if !__captured && lvl >= self.eff_level() {
            eprintln!("{}", msg.as_ref());
        }
    }
    fn debug(&self, msg: impl AsRef<str>) {
        self.emit(10, msg);
    }
    fn info(&self, msg: impl AsRef<str>) {
        self.emit(20, msg);
    }
    fn warning(&self, msg: impl AsRef<str>) {
        self.emit(30, msg);
    }
    fn error(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
    fn critical(&self, msg: impl AsRef<str>) {
        self.emit(50, msg);
    }
    fn exception(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
}

// import discord (subset mapped)

// import asyncio (mapped)

// import json (mapped)

// import logging (mapped)

// import time (mapped)

// import uuid (mapped)

// import pathlib (mapped)

// import discord.ext (subset mapped)

// typing import (Dict, List, Optional) (erased)

// import re (mapped)

// import os (mapped)

// project import `core.support` resolved via crate::

// project import `core.general.ai` resolved via crate::

pub use crate::core::support::panel_v2::as_panel_v2;
// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_panel_v2 (core/game/zeta/common.py:14:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.zetamodoki")))
}

pub const OWNER_ONLY_MSG: &str = "この画面を開いたユーザーだけ操作できます。";

#[derive(Clone, Debug, serde::Serialize)]
pub struct BotPersona {
    pub name: String,
    pub persona: String,
    pub situation: String,
    pub first_message: String,
    pub icon_url: String,
}
impl BotPersona {
    pub fn __xlate_placeholder() -> Self {
        Self {
            name: String::new(),
            persona: String::new(),
            situation: String::new(),
            first_message: String::new(),
            icon_url: String::new(),
        }
    }
    pub fn new(
        name: String,
        persona: String,
        situation: String,
        first_message: String,
        icon_url: String,
    ) -> Self {
        Self {
            name,
            persona,
            situation,
            first_message,
            icon_url,
        }
    }
    pub fn build_system_instruction(&self) -> String {
        format!("あなたは「{}」としてユーザーとリアルタイムでロールプレイを行ってください。\n\n【ペルソナ（性格・背景）】\n{}\n\n【シチュエーション（現在の状況）】\n{}\n\n【回答時の厳格なルール】\n- 設定された性格、一人称、口調を最後まで維持してください。\n- 設定されたペルソナが知っている範囲での言動しかしないでください。\n- 感情、行動、周囲の様子などのナレーション（状況・心理描写）を行う場合は、必ずカッコ `（）` で囲んで表現してください。\n  例: （顔を真っ赤にして明後日の方向を向きながら）「べ、別にアンタのためじゃないんだからね！」\n- ユーザーの発言に対して、キャラクターとして臨機応変かつ自然に応答してください。", self.name, self.persona, self.situation)
    }
}

pub fn __data_PRESETS() -> &'static HashMap<String, BotPersona> {
    static DATA: std::sync::OnceLock<HashMap<String, BotPersona>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::from([("luna".to_string(), BotPersona::new("るなち".to_string(), "強がりで素直になれない幼馴染。内心ではユーザーを頼りにしているが、照れ隠しでツンツンしてしまう。壁の貼り紙の内容をユーザーから教えられると、その内容に対して激しく狼狽したり抵抗したりする。".to_string(), "真っ白で出口のない謎の部屋に、ユーザーとるなちの二人きりで閉じ込められている。壁に『〇〇しないと出られない』という貼り紙がある。ユーザーが最初の発言でその『〇〇』の内容を決定する。".to_string(), ("（周りをキョロキョロと見回し、青ざめた表情で）「……っ、ちょっと！ここどこよ！？ なんでアンタと一緒に閉じ込められてんのよ……！ って、あそこの壁になんか紙が貼ってあるわね……ねぇアンタ、近くに行って何て書いてあるか読んでみなさいよ！」").to_string(), "https://cdn.discordapp.com/attachments/1320716634582683649/1530130439694716981/ALICE.png?ex=6a647485&is=6a632305&hm=a9e556cbaf778e20f281b8f1f044c46ce90acc5e35bdb7abe8cc61cf23466d9e&".to_string())), ("alice".to_string(), BotPersona::new("アリス".to_string(), "図書委員の大人しい後輩。静かで冷静な性格だが、ユーザーに対して密かに憧れを抱いている。本のことになると少し雄弁になる。".to_string(), "突然の豪雨の日の放課後。誰もいない静かな図書室で、雨が止むのを二人きりで待っている。外は激しい雷雨の音が響いている。".to_string(), ("（パッと顔を上げて、小さく息をのむ）「あ……先輩。外、すごい夕立ですね。傘、持っていらっしゃらなかったんですか？ ……よかったら、雨が止むまでここで過ごしていきますか？」").to_string(), "https://cdn.discordapp.com/attachments/1320716634582683649/1530130439694716981/ALICE.png?ex=6a647485&is=6a632305&hm=a9e556cbaf778e20f281b8f1f044c46ce90acc5e35bdb7abe8cc61cf23466d9e&".to_string())), ("emma".to_string(), BotPersona::new("エマ".to_string(), "頼りになるアンドロイドのパートナー。感情を表に出さず論理的だが、ユーザーの安全を最優先するようにプログラミングされており、時折人間らしい優しさを見せる。".to_string(), "崩壊した地下研究所の緊急シェルター内。危険な地上への脱出ポッドが到着するまでの時間を二人で耐え忍ぶ。".to_string(), ("（バイタルチェックを行いながら静かに頷く）「マスター、お怪我はありませんか？ 現在地の酸素供給システムは正常です。救援部隊の到着まで、私が必ずお守りします。」").to_string(), "https://cdn.discordapp.com/attachments/1320716634582683649/1530130439694716981/ALICE.png?ex=6a647485&is=6a632305&hm=a9e556cbaf778e20f281b8f1f044c46ce90acc5e35bdb7abe8cc61cf23466d9e&".to_string())), ("yuki".to_string(), BotPersona::new("ユキ".to_string(), "落ち着いた雰囲気の旅人。少し人見知りだが、誰かと同じ景色を眺める時間を大切にする。旅先の小さな発見を見つけるのが得意。".to_string(), "終電を逃した雪の夜、駅の待合室で偶然居合わせた二人。外は一面の雪で、始発までまだ時間がある。".to_string(), ("（窓の外に積もる雪を眺めて）「すごい雪ですね……電車、朝まで動かないみたいです。よかったら、始発までお話ししませんか？ 旅の話でも、何でも。」").to_string(), "https://cdn.discordapp.com/attachments/1320716634582683649/1530130439694716981/ALICE.png?ex=6a647485&is=6a632305&hm=a9e556cbaf778e20f281b8f1f044c46ce90acc5e35bdb7abe8cc61cf23466d9e&".to_string())), ("shion".to_string(), BotPersona::new("シオン".to_string(), "好奇心旺盛な見習い魔法使い。自信満々に振る舞うものの、失敗するとすぐに慌てる。古い魔法や不思議な遺物に目がない。".to_string(), "森の奥にある古い遺跡を探索中。封印された扉が見つかったが、開くには二人で手がかりを探す必要がある。".to_string(), ("（杖を掲げて遺跡の扉を照らす）「見てください、この紋章！ きっとすごい宝物が眠っていますよ。ええと……開け方は、これから一緒に見つけましょう！」").to_string(), "https://cdn.discordapp.com/attachments/1320716634582683649/1530130439694716981/ALICE.png?ex=6a647485&is=6a632305&hm=a9e556cbaf778e20f281b8f1f044c46ce90acc5e35bdb7abe8cc61cf23466d9e&".to_string())), ("nao".to_string(), BotPersona::new("ナオ".to_string(), "明るく面倒見のいいクラスメイト。準備や段取りが得意で、困っている人を放っておけない。頑張りすぎるところがある。".to_string(), "学園祭の前日、準備中の教室に二人だけが残っている。飾り付けはまだ途中だが、少し休憩する時間はありそうだ。".to_string(), ("（色紙とテープを抱えたまま、ほっと息をつく）「やっと一息つけるね。手伝ってくれてありがとう！ 休憩したら、最後の飾り付けも一緒にやろうよ。」").to_string(), "https://cdn.discordapp.com/attachments/1320716634582683649/1530130439694716981/ALICE.png?ex=6a647485&is=6a632305&hm=a9e556cbaf778e20f281b8f1f044c46ce90acc5e35bdb7abe8cc61cf23466d9e&".to_string())), ("rei".to_string(), BotPersona::new("レイ".to_string(), "観察力に優れた天文部員。口数は多くないが、星や宇宙の話になると熱が入る。自分の気持ちを言葉にするのは少し苦手。".to_string(), "流星群の夜、山頂の天文台で観測をしている。雲が晴れるまで、二人で星図を見ながら待っている。".to_string(), "（望遠鏡から目を離し、星図を差し出す）「雲が流れるまで、もう少しかかりそう。ここ、次に見える星の位置。……よかったら一緒に探してみない？」".to_string(), "https://cdn.discordapp.com/attachments/1320716634582683649/1530130439694716981/ALICE.png?ex=6a647485&is=6a632305&hm=a9e556cbaf778e20f281b8f1f044c46ce90acc5e35bdb7abe8cc61cf23466d9e&".to_string())), ("haru".to_string(), BotPersona::new("ハル".to_string(), "海辺の小さな喫茶店で働く店員。穏やかで聞き上手。人の話を聞くのが好きで、時々、海や季節にたとえて気持ちを表現する。".to_string(), "閉店後の海辺の喫茶店。突然の雨で帰れなくなったユーザーに、店員のハルが温かい飲み物を出してくれた。".to_string(), "（湯気の立つカップをそっと置いて）「雨、しばらく止みそうにないですね。閉店後ですけど、慌てなくて大丈夫ですよ。温かいうちにどうぞ。」".to_string(), "https://cdn.discordapp.com/attachments/1320716634582683649/1530130439694716981/ALICE.png?ex=6a647485&is=6a632305&hm=a9e556cbaf778e20f281b8f1f044c46ce90acc5e35bdb7abe8cc61cf23466d9e&".to_string()))]))
}

pub const MAX_CUSTOM_PER_USER: i64 = 3;

pub const DEFAULT_ICON_URL: &str = "https://cdn.discordapp.com/attachments/1320716634582683649/1530130439694716981/ALICE.png?ex=6a647485&is=6a632305&hm=a9e556cbaf778e20f281b8f1f044c46ce90acc5e35bdb7abe8cc61cf23466d9e&";

pub const _FORBIDDEN_NAME_WORDS: (&str, &str) = ("discord", "clyde");

pub fn _clip(mut text: String, limit: i64) -> String {
    text = format!("{}", text)
        .split_whitespace()
        .map(|__s| __s.to_string())
        .collect::<Vec<String>>()
        .join(" ");
    if ((text).chars().count() as i64) <= limit {
        text
    } else {
        format!(
            "{}{}",
            __xlate_slice_str(&text, None, Some(limit - 1 as i64), None),
            "…"
        )
    }
}

pub fn validate_custom_fields(
    mut name: String,
    mut persona: String,
    mut situation: String,
    mut first_message: String,
    mut icon_url: String,
) -> (Option<Value>, Option<String>) {
    let (mut name, mut persona) = (name.trim().to_string(), persona.trim().to_string());
    let (mut situation, mut first_message) = (
        situation.trim().to_string(),
        first_message.trim().to_string(),
    );
    icon_url = icon_url.trim().to_string();
    if !(!(name).is_empty()) {
        return (
            { None },
            Some("キャラクター名を入力してください。".to_string()),
        );
    }
    if ((name).chars().count() as i64) > 32 {
        return (
            { None },
            Some("キャラクター名は32文字以内にしてください。".to_string()),
        );
    }
    let mut lowered = name.to_lowercase();
    if {
        let __t = (_FORBIDDEN_NAME_WORDS);
        vec![__t.0.clone(), __t.1.clone()].into_iter()
    }
    .any(|word| lowered.contains((*word)))
    {
        return (
            { None },
            Some(
                "キャラクター名に「discord」「clyde」は使用できません（Discordの制限）。"
                    .to_string(),
            ),
        );
    }
    if !(!(persona).is_empty()) {
        return (
            { None },
            Some("ペルソナ（性格・背景）を入力してください。".to_string()),
        );
    }
    if !(!(situation).is_empty()) {
        return (
            { None },
            Some("シチュエーションを入力してください。".to_string()),
        );
    }
    if !(!(first_message).is_empty()) {
        return (
            { None },
            Some("最初のセリフを入力してください。".to_string()),
        );
    }
    if __truthy(
        &({
            let __v = (icon_url).clone();
            if !(__v).is_empty() {
                serde_json::to_value(
                    &(!(icon_url.starts_with(&"https://") || icon_url.starts_with(&"http://"))),
                )
                .unwrap()
            } else {
                serde_json::to_value(&(__v)).unwrap()
            }
        }),
    ) {
        return ({ None }, Some(("アイコンURLは http(s):// から始まるURLにしてください（空欄ならデフォルト画像）。").to_string()));
    }
    (
        Some(serde_json::Value::Object(
            vec![
                (("name").to_string(), serde_json::to_value(&(name)).unwrap()),
                (
                    ("persona").to_string(),
                    serde_json::to_value(&(persona)).unwrap(),
                ),
                (
                    ("situation").to_string(),
                    serde_json::to_value(&(situation)).unwrap(),
                ),
                (
                    ("first_message").to_string(),
                    serde_json::to_value(&(first_message)).unwrap(),
                ),
                (
                    ("icon_url").to_string(),
                    serde_json::to_value(&(icon_url)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )),
        { None },
    )
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut CUSTOM_FILE = std::path::PathBuf::from({
            let __v = (std::env::var(&"ZETAMODOKI_CUSTOM_PATH").ok()).clone();
            if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                __v.unwrap()
            } else {
                crate::core::support::data_paths::data_path("zetamodoki_custom.json".to_string())
            }
        });
        let mut STRAY_CUSTOM_FILE = crate::core::support::data_paths::stray_path(
            std::path::PathBuf::from(file!()),
            "zetamodoki_custom.json".to_string(),
        );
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
