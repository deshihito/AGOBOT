//! 通常メッセージで使えるダイス機能。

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

// from __future__ import annotations (compile-time only)

pub use crate::core::support::emojis::DICE;

// import random (mapped)

// import re (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/dice/cog.py:8:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/dice/cog.py:9:0)

pub const MAX_SIDES_DIGITS: i64 = 1000;

pub const MAX_DICE_COUNT: i64 = 100;

pub fn __data__DICE_PATTERN() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"^([0-9]+)(id|d)(any|[0-9]+)(?:\\s+(int8))?$"))
}

pub fn parse_dice_message(content: String) -> Option<(i64, String, Option<i64>, bool)> {
    let mut r#match = __data__DICE_PATTERN().fullmatch(
        &{
            let __v = (content).clone();
            if !__v.is_empty() {
                __v
            } else {
                ""
            }
        }
        .strip(),
    );
    if !((r#match).is_some()) {
        return None;
    }
    let (mut count_text, mut operator, mut sides_text, mut int8_text) =
        r#match.as_ref().unwrap().groups();
    let mut int8 = int8_text == "int8";
    let mut count = (count_text as i64);
    if count < 1 || count > MAX_DICE_COUNT {
        return Some((count, operator, -1, int8));
    }
    if sides_text == "any" {
        return Some((count, operator, (), int8));
    }
    let mut sides = (sides_text as i64);
    if sides < 1 || ((sides_text).len() as i64) > MAX_SIDES_DIGITS {
        return Some((count, operator, -1, int8));
    }
    Some((count, operator, sides, int8))
}

// UNIMPLEMENTED: function `roll_dice` has unannotated parameter(s): rng (core/game/dice/cog.py:43:0)

// UNIMPLEMENTED: class DiceCog: inheritance from commands.Cog is not supported in v1 (core/game/dice/cog.py:48:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/dice/cog.py:84:0)

pub fn main() {
    let mut MAX_SIDES = todo!("UNIMPLEMENTED: `**` with dynamic integer exponent is unsupported in Rust (sign determines i64 vs f64 return type in Python)");
}
