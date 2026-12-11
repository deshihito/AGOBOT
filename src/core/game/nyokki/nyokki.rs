//! にょっきゲーム（元ネタ: たけのこニョッキ）の進行ロジック（Discord 非依存）。
//!
//! 順番は決まっておらず、各プレイヤーが自分のタイミングで次の番号を
//! チャットで「1ニョッキ！」のように宣言する。宣言はこのモジュールの
//! ``parse_declaration`` で全文一致のパターンとして判定する。
//!
//! ルール:
//! - 対象番号への最初の正しい宣言が来たら、その人は勝ち抜け候補になる。
//!   最初の宣言から ``GRACE_SECONDS`` 以内に同じ番号をもう1人が宣言したら
//!   「同時宣言（カブり）」で両者とも1アウトを取り、ラウンドは終了する。
//!   猶予を過ぎれば最初の宣言者が勝ち抜け、対象番号が次へ進む。
//! - 対象でない番号を宣言した人は1アウトを取り、そのラウンドは退場
//!   （ラウンド自体は続く）。
//! - 宣言が無いままウィンドウ（``WINDOW_SECONDS``）が過ぎたら1回だけ
//!   延長し、それでも無ければアウト無しでラウンドを強制終了する。
//! - 勝ち抜けが進んで未宣言が1人だけ残ったら、その人が1アウトを取って
//!   ラウンド終了。3アウトで脱落。脱落者を除いて1人だけ残れば優勝、
//!   全員が同時に脱落条件に達したら引き分け。``MAX_ROUNDS`` ラウンドで
//!   決着しなければ、アウトの少ない人の勝ち（同数なら共同優勝）。
//!
//! 時刻は呼び出し側が単調時計の秒で渡す前提（テストで差し替え可能にする）。

#[derive(Clone, Debug)]
struct __XlateMatch {
    groups: Vec<Option<String>>,
    start: i64,
    end: i64,
}
impl __XlateMatch {
    fn group(&self, __i: i64) -> String {
        self.groups
            .get(__i as usize)
            .cloned()
            .flatten()
            .unwrap_or_default()
    }
    fn groups(&self) -> Vec<String> {
        self.groups
            .iter()
            .skip(1)
            .map(|__g| __g.clone().unwrap_or_default())
            .collect()
    }
    fn start(&self) -> i64 {
        self.start
    }
    fn end(&self) -> i64 {
        self.end
    }
    fn span(&self) -> (i64, i64) {
        (self.start, self.end)
    }
}
#[derive(Clone)]
struct __XlatePattern {
    re: regex::Regex,
}
impl __XlatePattern {
    fn new(__pat: &str) -> Self {
        let __translated = __pat.replace("(?P<", "(?<");
        Self {
            re: regex::Regex::new(&__translated).unwrap_or_else(|__e| panic!("re.error: {}", __e)),
        }
    }
    fn __captures(&self, __text: &str, __anchored: bool, __full: bool) -> Option<__XlateMatch> {
        let __caps = if __full {
            let __re = regex::Regex::new(&format!("^(?:{})$", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else if __anchored {
            let __re = regex::Regex::new(&format!("^(?:{})", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else {
            self.re.captures(__text)?
        };
        let __whole = __caps.get(0)?;
        let __groups: Vec<Option<String>> = (0..__caps.len())
            .map(|__i| __caps.get(__i).map(|__m| __m.as_str().to_string()))
            .collect();
        Some(__XlateMatch {
            groups: __groups,
            start: __text[..__whole.start()].chars().count() as i64,
            end: __text[..__whole.end()].chars().count() as i64,
        })
    }
    fn search(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, false)
    }
    fn match_(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, true, false)
    }
    fn fullmatch(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, true)
    }
    fn findall(&self, __text: &str) -> Vec<String> {
        if self.re.captures_len() > 1 {
            self.re
                .captures_iter(__text)
                .map(|__c| {
                    __c.get(1)
                        .map(|__m| __m.as_str().to_string())
                        .unwrap_or_default()
                })
                .collect()
        } else {
            self.re
                .find_iter(__text)
                .map(|__m| __m.as_str().to_string())
                .collect()
        }
    }
    fn findall_groups(&self, __text: &str) -> Vec<Vec<String>> {
        self.re
            .captures_iter(__text)
            .map(|__c| {
                (1..__c.len())
                    .map(|__i| {
                        __c.get(__i)
                            .map(|__m| __m.as_str().to_string())
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .collect()
    }
    fn sub(&self, __repl: &str, __text: &str) -> String {
        let mut __translated = String::new();
        let mut __chars = __repl.chars().peekable();
        while let Some(__c) = __chars.next() {
            if __c == '\\' {
                match __chars.peek() {
                    Some(__d) if __d.is_ascii_digit() => {
                        __translated.push('$');
                        __translated.push(__chars.next().unwrap());
                    }
                    Some('g') => {
                        __chars.next();
                        if __chars.peek() == Some(&'<') {
                            __chars.next();
                            __translated.push('$');
                            while let Some(__n) = __chars.next() {
                                if __n == '>' {
                                    break;
                                }
                                __translated.push(__n);
                            }
                        } else {
                            __translated.push_str("$$g");
                        }
                    }
                    Some('\\') => {
                        __chars.next();
                        __translated.push_str("$$");
                    }
                    _ => __translated.push_str("$$"),
                }
            } else if __c == '$' {
                __translated.push_str("$$");
            } else {
                __translated.push(__c);
            }
        }
        self.re
            .replace_all(__text, __translated.as_str())
            .into_owned()
    }
    fn split(&self, __text: &str) -> Vec<String> {
        self.re.split(__text).map(|__s| __s.to_string()).collect()
    }
}

// import random (mapped)

// import re (mapped)

// UNIMPLEMENTED: import `unicodedata` has no Rust mapping (core/game/nyokki/nyokki.py:26:0)

pub const MIN_PLAYERS: i64 = 2;

pub const MAX_PLAYERS: i64 = 8;

pub const MAX_OUTS: i64 = 3;

pub const MAX_ROUNDS: i64 = 10;

pub const WINDOW_SECONDS: f64 = 10.0;

pub const GRACE_SECONDS: f64 = 2.0;

pub const CPU_DECLARE_CHANCE: f64 = 0.8;

pub const CPU_WRONG_CHANCE: f64 = 0.1;

pub fn __data__DECLARATION_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"^(\\d{1,2})\\s*(?:ニョッキ|にょっき)[!。.…ー~]*$"))
}

// UNIMPLEMENTED: function `parse_declaration` has unannotated parameter(s): text (core/game/nyokki/nyokki.py:42:0)

// UNIMPLEMENTED: class NyokkiSession: field `players` has no usable type annotation (from the __init__ parameter) (core/game/nyokki/nyokki.py:58:0)

fn main() {}
