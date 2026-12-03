//! data/ 保存先のパス解決と、保存先ずれ期間のデータの移行読み取り。
//! 元: core/support/data_paths.py
//!
//! 移行読み取りの意味論（原本どおり）:
//! - 書き込みは常に正規パスだけに行う（ここでは扱わない）
//! - 読み取りは正規パスを正とする。stray は「正規ファイルが存在しない
//!   （読めない）ときだけ」初回移行として読む
//! - 正規ファイルが存在する場合は stray があっても無視し、警告は
//!   プロセス内で同じ stray につき1回だけ
//!
//! ファイル読み取りそのものは配線側の責務とし、ここではパス計算・
//! JSON パース・マージ・読み取り方針の決定だけを移植する。

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// JSON 値（Python の json.loads の結果の再現。オブジェクトは挿入順保持）。
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn as_object(&self) -> Option<&Vec<(String, Json)>> {
        match self {
            Json::Object(pairs) => Some(pairs),
            _ => None,
        }
    }
}

/// JSON テキストを読む。壊れている場合は None（Python 版 read_json の
/// 文字列入力版: 例外は全て None に倒す）。
pub fn read_json_str(text: &str) -> Option<Json> {
    let mut parser = Parser {
        bytes: text.as_bytes(),
        pos: 0,
    };
    parser.skip_ws();
    let value = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return None;
    }
    Some(value)
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Parser<'_> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\n' | b'\r')
        {
            self.pos += 1;
        }
    }
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }
    fn parse_value(&mut self) -> Option<Json> {
        match self.peek()? {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => self.parse_string().map(Json::Str),
            b't' => self.parse_lit("true", Json::Bool(true)),
            b'f' => self.parse_lit("false", Json::Bool(false)),
            b'n' => self.parse_lit("null", Json::Null),
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => None,
        }
    }
    fn parse_lit(&mut self, lit: &str, value: Json) -> Option<Json> {
        if self.bytes[self.pos..].starts_with(lit.as_bytes()) {
            self.pos += lit.len();
            Some(value)
        } else {
            None
        }
    }
    fn parse_object(&mut self) -> Option<Json> {
        self.pos += 1;
        let mut pairs = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Some(Json::Object(pairs));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return None;
            }
            self.pos += 1;
            self.skip_ws();
            let value = self.parse_value()?;
            pairs.push((key, value));
            self.skip_ws();
            match self.peek()? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    return Some(Json::Object(pairs));
                }
                _ => return None,
            }
        }
    }
    fn parse_array(&mut self) -> Option<Json> {
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Some(Json::Array(items));
        }
        loop {
            self.skip_ws();
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek()? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    return Some(Json::Array(items));
                }
                _ => return None,
            }
        }
    }
    fn parse_string(&mut self) -> Option<String> {
        if self.peek() != Some(b'"') {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        loop {
            let byte = self.peek()?;
            self.pos += 1;
            match byte {
                b'"' => return Some(out),
                b'\\' => {
                    let esc = self.peek()?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let cp = self.parse_hex4()?;
                            if (0xD800..0xDC00).contains(&cp) {
                                // サロゲートペア
                                if self.peek() == Some(b'\\') {
                                    self.pos += 1;
                                    if self.peek() == Some(b'u') {
                                        self.pos += 1;
                                        let lo = self.parse_hex4()?;
                                        let combined =
                                            0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                                        out.push(char::from_u32(combined)?);
                                    } else {
                                        return None;
                                    }
                                } else {
                                    return None;
                                }
                            } else {
                                out.push(char::from_u32(cp)?);
                            }
                        }
                        _ => return None,
                    }
                }
                _ => {
                    // UTF-8 の継続バイトも含め、そのまま文字列へ取り込む。
                    let start = self.pos - 1;
                    let mut end = self.pos;
                    while end < self.bytes.len() && (self.bytes[end] & 0xC0) == 0x80 {
                        end += 1;
                    }
                    out.push_str(std::str::from_utf8(&self.bytes[start..end]).ok()?);
                    self.pos = end;
                }
            }
        }
    }
    fn parse_hex4(&mut self) -> Option<u32> {
        if self.pos + 4 > self.bytes.len() {
            return None;
        }
        let text = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4]).ok()?;
        let value = u32::from_str_radix(text, 16).ok()?;
        self.pos += 4;
        Some(value)
    }
    fn parse_number(&mut self) -> Option<Json> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        let mut is_float = false;
        if self.peek() == Some(b'.') {
            is_float = true;
            self.pos += 1;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        if !is_float {
            if let Ok(int) = text.parse::<i64>() {
                return Some(Json::Int(int));
            }
        }
        text.parse::<f64>().ok().map(Json::Float)
    }
}

/// 正規の保存先 `<repo>/data/<filename>` を返す（Python 版 data_path）。
pub fn data_path(repo_root: &Path, filename: &str) -> PathBuf {
    repo_root.join("data").join(filename)
}

/// 再編前の計算で指していた旧保存先を返す（Python 版 stray_path）。
/// モジュールファイルの2階層上 / "data" / filename。
pub fn stray_path(module_file: &Path, filename: &str) -> PathBuf {
    let parent = module_file.parent().unwrap_or(Path::new(""));
    let grandparent = parent.parent().unwrap_or(Path::new(""));
    grandparent.join("data").join(filename)
}

/// dict 型ストアのマージ（Python 版 fill_merge）: 旧パス (stray) を主、
/// 正規パスは補完のみ。現在の load_migrated はマージを行わないため、
/// 旧意味論の記録として残すヘルパー。
/// どちらかが dict でなければ stray をそのまま返す。dict 同士では
/// 1階層だけ再帰し、stray 側の値が優先する。
pub fn fill_merge(canonical: &Json, stray: &Json) -> Json {
    let (Some(canon_pairs), Some(stray_pairs)) = (canonical.as_object(), stray.as_object()) else {
        return stray.clone();
    };
    let mut merged = canon_pairs.clone();
    for (key, stray_value) in stray_pairs {
        let existing = merged.iter_mut().find(|(k, _)| k == key);
        match existing {
            Some((_, canon_value)) => {
                if let (Some(canon_inner), Some(stray_inner)) =
                    (canon_value.as_object().cloned(), stray_value.as_object())
                {
                    let mut inner = canon_inner;
                    for (inner_key, inner_value) in stray_inner {
                        match inner.iter_mut().find(|(k, _)| k == inner_key) {
                            Some((_, slot)) => *slot = inner_value.clone(),
                            None => inner.push((inner_key.clone(), inner_value.clone())),
                        }
                    }
                    *canon_value = Json::Object(inner);
                } else {
                    *canon_value = stray_value.clone();
                }
            }
            None => merged.push((key.clone(), stray_value.clone())),
        }
    }
    Json::Object(merged)
}

/// stray 無視の警告をプロセス内で1回だけ出すための記録
/// （Python 版 _warned_strays / note_stray_ignored）。
#[derive(Debug, Default)]
pub struct StrayWarner {
    warned: HashSet<String>,
}

impl StrayWarner {
    pub fn new() -> Self {
        Self::default()
    }
    /// 警告すべきなら true を返す（同じ stray については1回だけ）。
    /// 実際にログを出すのは呼び出し側。
    pub fn note_stray_ignored(&mut self, stray: &Path) -> bool {
        self.warned.insert(stray.to_string_lossy().into_owned())
    }
}

/// load_migrated の決定結果。
#[derive(Debug, Clone, PartialEq)]
pub struct LoadOutcome {
    /// 返すべき生データ。どちらにも読めるデータが無ければ None。
    pub value: Option<Json>,
    /// stray を無視した旨の警告を出すべきか（正規があり stray もある場合）。
    pub warn_stray_ignored: bool,
}

/// 正規パスを正として読み取る方針（Python 版 load_migrated）。
/// canonical / stray は各パスの read_json 結果（読めなければ None）。
/// `fill` 引数は旧意味論の互換用で現在の意味論では使わないため持たない。
pub fn load_migrated(canonical: Option<Json>, stray: Option<Json>, same_path: bool) -> LoadOutcome {
    if let Some(value) = canonical {
        let warn = !same_path && stray.is_some();
        return LoadOutcome {
            value: Some(value),
            warn_stray_ignored: warn,
        };
    }
    if !same_path {
        return LoadOutcome {
            value: stray,
            warn_stray_ignored: false,
        };
    }
    LoadOutcome {
        value: None,
        warn_stray_ignored: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(pairs: Vec<(&str, Json)>) -> Json {
        Json::Object(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    #[test]
    fn paths_match_python() {
        // オラクル: stray_path("/repo/core/support/storage.py", "foo.json")
        //   == /repo/core/data/foo.json
        assert_eq!(
            stray_path(Path::new("/repo/core/support/storage.py"), "foo.json"),
            PathBuf::from("/repo/core/data/foo.json")
        );
        assert_eq!(
            data_path(Path::new("/repo"), "foo.json"),
            PathBuf::from("/repo/data/foo.json")
        );
    }

    #[test]
    fn fill_merge_matches_python() {
        // オラクル（原本実行）で採取した4ケース。
        let merged = fill_merge(
            &obj(vec![
                ("a", Json::Int(1)),
                ("b", obj(vec![("x", Json::Int(1)), ("y", Json::Int(2))])),
            ]),
            &obj(vec![
                ("b", obj(vec![("y", Json::Int(3)), ("z", Json::Int(4))])),
                ("c", Json::Int(5)),
            ]),
        );
        assert_eq!(
            merged,
            obj(vec![
                ("a", Json::Int(1)),
                (
                    "b",
                    obj(vec![
                        ("x", Json::Int(1)),
                        ("y", Json::Int(3)),
                        ("z", Json::Int(4))
                    ])
                ),
                ("c", Json::Int(5)),
            ])
        );
        let list = Json::Array(vec![Json::Int(1), Json::Int(2)]);
        assert_eq!(fill_merge(&obj(vec![("a", Json::Int(1))]), &list), list);
        assert_eq!(
            fill_merge(&list, &obj(vec![("a", Json::Int(1))])),
            obj(vec![("a", Json::Int(1))])
        );
        assert_eq!(
            fill_merge(
                &obj(vec![("a", obj(vec![("n", Json::Int(1))]))]),
                &obj(vec![("a", Json::Int(7))])
            ),
            obj(vec![("a", Json::Int(7))])
        );
    }

    #[test]
    fn load_migrated_policy() {
        let canon = obj(vec![("v", Json::Int(1))]);
        let stray = obj(vec![("v", Json::Int(2))]);
        // 正規あり・stray あり → 正規を返し警告する。
        let out = load_migrated(Some(canon.clone()), Some(stray.clone()), false);
        assert_eq!(out.value, Some(canon.clone()));
        assert!(out.warn_stray_ignored);
        // 正規あり・stray なし → 警告なし。
        let out = load_migrated(Some(canon.clone()), None, false);
        assert_eq!(out.value, Some(canon));
        assert!(!out.warn_stray_ignored);
        // 正規なし・stray あり → 初回移行として stray。
        let out = load_migrated(None, Some(stray.clone()), false);
        assert_eq!(out.value, Some(stray));
        // 同一パスなら stray は見ない。
        let out = load_migrated(None, Some(obj(vec![])), true);
        assert_eq!(out.value, None);
        // どちらもなし → None。
        assert_eq!(load_migrated(None, None, false).value, None);
    }

    #[test]
    fn warner_warns_once_per_stray() {
        let mut warner = StrayWarner::new();
        assert!(warner.note_stray_ignored(Path::new("/x/data/a.json")));
        assert!(!warner.note_stray_ignored(Path::new("/x/data/a.json")));
        assert!(warner.note_stray_ignored(Path::new("/x/data/b.json")));
    }

    #[test]
    fn read_json_str_parses_and_rejects() {
        assert_eq!(
            read_json_str(r#"{"a": [1, 2.5, "x", true, null]}"#),
            Some(obj(vec![(
                "a",
                Json::Array(vec![
                    Json::Int(1),
                    Json::Float(2.5),
                    Json::Str("x".into()),
                    Json::Bool(true),
                    Json::Null
                ]),
            )]))
        );
        assert_eq!(read_json_str("{broken"), None);
        assert_eq!(read_json_str(""), None);
        assert_eq!(read_json_str("123"), Some(Json::Int(123)));
    }
}
