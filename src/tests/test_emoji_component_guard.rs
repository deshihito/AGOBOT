//! アプリ絵文字ロールアウトの同型バグ再発防止ガード。
//!
//! Discord はコンポーネントの label / placeholder 文字列内ではカスタム絵文字
//! markup を描画しない (本文/TextDisplay/Embed では描画される)。そのため:
//!
//! - label= / placeholder= 引数に core.support.emojis の定数や "<:" markup を埋めない
//!   (絵文字は emoji= 引数側で持たせる)。
//! - 通常文字列 (f文字列でないセグメント) に {MUSIC} のような定数名
//!   プレースホルダを残さない (暗黙の文字列連結で f文字列に混ざると
//!   そのセグメントだけ展開されず波括弧ごと表示される)。
//!
//! 対象は修正済みモジュール群。入力書式の例示 placeholder や Embed の
//! title は描画・用途が異なるため対象外 (監査で個別に disposition 済み)。

use std::path::PathBuf;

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

// UNIMPLEMENTED: import `ast` has no Rust mapping (tests/test_emoji_component_guard.py:15:0)

// import re (mapped)

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_emoji_component_guard.py:18:0)

// import pathlib (mapped)

pub fn __data_REPO_ROOT() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
    })
}

pub fn __data__SINGLE_BRACE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"(?<!\\{)\\{([A-Za-z_][A-Za-z0-9_]*)\\}(?!\\})"))
}

// UNIMPLEMENTED: function `_emoji_names` has unannotated parameter(s): tree (tests/test_emoji_component_guard.py:33:0)

// UNIMPLEMENTED: function `_value_uses_emoji` has unannotated parameter(s): node, emoji_names (tests/test_emoji_component_guard.py:52:0)

// UNIMPLEMENTED: function `_violations` has unannotated parameter(s): path (tests/test_emoji_component_guard.py:63:0)

// UNIMPLEMENTED: class EmojiComponentGuardTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_emoji_component_guard.py:103:0)

// UNIMPLEMENTED: class ChessShogiPageOptionsEmojiTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_emoji_component_guard.py:111:0)

// UNIMPLEMENTED: class BinjouViewEmojiTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_emoji_component_guard.py:124:0)

// UNIMPLEMENTED: class SpatialControlViewEmojiTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_emoji_component_guard.py:139:0)

pub fn main() {
    let mut TARGET_FILES = vec![
        todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
        __data_REPO_ROOT().join("core/support/binjou.py"),
        __data_REPO_ROOT().join("core/game/chess/cog.py"),
        __data_REPO_ROOT().join("core/game/shogi/cog.py"),
    ];
    unittest.main();
}
