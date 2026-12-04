//! MIQ のユーザー設定 (prefs) の永続化。
//!
//! 元: core/general/miq/miq.py の MIQ_FILE / _miq_read_file /
//!     _miq_write_file / _miq_root / miq_get_prefs / miq_is_refusing /
//!     miq_save_prefs。
//!
//! 保存先は環境変数 MIQ_DATA_PATH、無ければ data/miq.json
//! (features::game::data_file 経由で AGOBOT_DATA_DIR も尊重する)。
//! 形式は Python 版と同一の {"users": {str(user_id): prefs}} で、
//! 書き込みは shared::json_store::write_atomic (tmp + replace) を使う。
//! 整形規則 (既定値補完・不正値の無視・既定どおりなら保存しない) は
//! ロジック層 (logic::general::miq::prefs) の関数を使う。
//!
//! Python 版との差分:
//! - 旧保存先 (core/data/miq.json) からの読み取り移行は、Rust 版の
//!   ディレクトリ構成に相当パスが無いため行わない。
//! - JSON のパース/文字列化は同梱の最小実装 (miq::json 型向け)。
//!   文字列化は json.dumps(ensure_ascii=False) の区切り (", " / ": ")
//!   とエスケープ規則に合わせる。

use std::path::PathBuf;

use crate::logic::general::miq::json::Json;
use crate::logic::general::miq::prefs::{
    clean_prefs_for_save, get_prefs, is_refusing, save_action, MiqPrefs, SaveAction,
};
use crate::shared::json_store::write_atomic;

/// MIQ 設定ファイルのパス (MIQ_FILE 相当)。
pub fn miq_path() -> PathBuf {
    match std::env::var_os("MIQ_DATA_PATH") {
        Some(path) if !path.is_empty() => PathBuf::from(path),
        _ => crate::features::game::data_file("miq.json"),
    }
}

/// prefs の保存ストア (_miq_root の保持分 + ファイル読み書き)。
pub struct MiqStore {
    path: PathBuf,
    root: Json,
}

impl MiqStore {
    /// 既定パスから読み込む。ファイルが無い/壊れている場合は空で始める
    /// (壊れている場合は Python 版どおり .broken-<unix秒> へ退避する)。
    pub fn load_default() -> Self {
        Self::load_from(miq_path())
    }

    pub fn load_from(path: PathBuf) -> Self {
        let root = match std::fs::read_to_string(&path) {
            Ok(text) => match parse_json(&text) {
                Some(mut value) => {
                    if !matches!(value.get("users"), Some(Json::Obj(_))) {
                        set_key(&mut value, "users", Json::Obj(Vec::new()));
                    }
                    value
                }
                None => {
                    tracing::warn!(
                        "MIQ: {} の読み込みに失敗しました。壊れたファイルを退避して続行します",
                        path.display()
                    );
                    let stamp = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    let broken = path.with_file_name(format!(
                        "{}.broken-{}",
                        path.file_name().unwrap_or_default().to_string_lossy(),
                        stamp
                    ));
                    let _ = std::fs::rename(&path, &broken);
                    Json::Obj(vec![("users".to_string(), Json::Obj(Vec::new()))])
                }
            },
            Err(_) => Json::Obj(vec![("users".to_string(), Json::Obj(Vec::new()))]),
        };
        MiqStore { path, root }
    }

    fn users(&self) -> Json {
        self.root
            .get("users")
            .cloned()
            .unwrap_or(Json::Obj(Vec::new()))
    }

    /// ユーザーの MIQ 設定 (miq_get_prefs)。
    pub fn prefs(&self, user_id: u64) -> MiqPrefs {
        get_prefs(&self.users(), user_id as i64)
    }

    /// そのユーザーが引用を拒否しているか (miq_is_refusing)。
    pub fn is_refusing(&self, user_id: Option<u64>) -> bool {
        is_refusing(&self.users(), user_id.map(|id| id as i64))
    }

    /// 設定を保存する (miq_save_prefs)。成功で true。
    /// 既定値どおりの設定は保存せず、既存エントリがあれば消す。
    pub fn save_prefs(&mut self, user_id: u64, prefs: &MiqPrefs) -> bool {
        let clean = clean_prefs_for_save(&prefs_to_json(prefs));
        let key = user_id.to_string();
        let mut users = match self.users() {
            Json::Obj(pairs) => pairs,
            _ => Vec::new(),
        };
        match save_action(&clean) {
            SaveAction::Remove => users.retain(|(k, _)| k != &key),
            SaveAction::Store => {
                if let Some(slot) = users.iter_mut().find(|(k, _)| k == &key) {
                    slot.1 = clean;
                } else {
                    users.push((key, clean));
                }
            }
        }
        set_key(&mut self.root, "users", Json::Obj(users));
        let payload = dump_json(&self.root);
        match write_atomic(&self.path, &payload) {
            Ok(()) => true,
            Err(error) => {
                tracing::error!(
                    "MIQ: {} への保存に失敗しました: {}",
                    self.path.display(),
                    error
                );
                false
            }
        }
    }
}

fn set_key(obj: &mut Json, key: &str, value: Json) {
    if let Json::Obj(pairs) = obj {
        if let Some(slot) = pairs.iter_mut().find(|(k, _)| k == key) {
            slot.1 = value;
        } else {
            pairs.push((key.to_string(), value));
        }
    }
}

/// 型付き prefs を保存用 JSON にする (キーは MIQ_DEFAULT_PREFS の定義順)。
pub fn prefs_to_json(prefs: &MiqPrefs) -> Json {
    Json::Obj(vec![
        ("grayscale".to_string(), Json::Bool(prefs.grayscale)),
        ("color_text".to_string(), Json::Bool(prefs.color_text)),
        ("flip".to_string(), Json::Bool(prefs.flip)),
        ("bold".to_string(), Json::Bool(prefs.bold)),
        ("full".to_string(), Json::Bool(prefs.full)),
        ("gif".to_string(), Json::Bool(prefs.gif)),
        (
            "font".to_string(),
            match &prefs.font {
                Some(key) => Json::Str(key.clone()),
                None => Json::Null,
            },
        ),
        ("theme".to_string(), Json::Str(prefs.theme.clone())),
        ("format".to_string(), Json::Str(prefs.format.clone())),
        ("refuse".to_string(), Json::Bool(prefs.refuse)),
    ])
}

// ------------------------------------------------------------
// 最小 JSON パーサ/シリアライザ (miq::json 型向け)
// ------------------------------------------------------------

/// JSON テキストを miq::Json へ読む。整数リテラルは Int、それ以外の
/// 数値は Num になる (Python の json.load が int/float を区別するのと
/// 同じ)。読めなければ None。
pub fn parse_json(text: &str) -> Option<Json> {
    let mut parser = Parser {
        chars: text.chars().collect(),
        pos: 0,
    };
    parser.skip_ws();
    let value = parser.value()?;
    parser.skip_ws();
    if parser.pos != parser.chars.len() {
        return None;
    }
    Some(value)
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t' | '\n' | '\r')) {
            self.pos += 1;
        }
    }

    fn value(&mut self) -> Option<Json> {
        match self.peek()? {
            '{' => {
                self.pos += 1;
                let mut pairs = Vec::new();
                self.skip_ws();
                if self.peek() == Some('}') {
                    self.pos += 1;
                    return Some(Json::Obj(pairs));
                }
                loop {
                    self.skip_ws();
                    let key = match self.value()? {
                        Json::Str(s) => s,
                        _ => return None,
                    };
                    self.skip_ws();
                    if self.peek() != Some(':') {
                        return None;
                    }
                    self.pos += 1;
                    self.skip_ws();
                    let val = self.value()?;
                    pairs.push((key, val));
                    self.skip_ws();
                    match self.peek()? {
                        ',' => self.pos += 1,
                        '}' => {
                            self.pos += 1;
                            return Some(Json::Obj(pairs));
                        }
                        _ => return None,
                    }
                }
            }
            '[' => {
                self.pos += 1;
                let mut items = Vec::new();
                self.skip_ws();
                if self.peek() == Some(']') {
                    self.pos += 1;
                    return Some(Json::Arr(items));
                }
                loop {
                    self.skip_ws();
                    items.push(self.value()?);
                    self.skip_ws();
                    match self.peek()? {
                        ',' => self.pos += 1,
                        ']' => {
                            self.pos += 1;
                            return Some(Json::Arr(items));
                        }
                        _ => return None,
                    }
                }
            }
            '"' => self.string().map(Json::Str),
            't' => self.literal("true").map(|_| Json::Bool(true)),
            'f' => self.literal("false").map(|_| Json::Bool(false)),
            'n' => self.literal("null").map(|_| Json::Null),
            '-' | '0'..='9' => self.number(),
            _ => None,
        }
    }

    fn literal(&mut self, word: &str) -> Option<()> {
        for expected in word.chars() {
            if self.peek() != Some(expected) {
                return None;
            }
            self.pos += 1;
        }
        Some(())
    }

    fn string(&mut self) -> Option<String> {
        if self.peek() != Some('"') {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        loop {
            let c = self.peek()?;
            self.pos += 1;
            match c {
                '"' => return Some(out),
                '\\' => {
                    let esc = self.peek()?;
                    self.pos += 1;
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'b' => out.push('\u{8}'),
                        'f' => out.push('\u{c}'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let hi = self.hex4()?;
                            if (0xD800..0xDC00).contains(&hi) {
                                // サロゲートペア
                                if self.peek() == Some('\\') {
                                    self.pos += 1;
                                    if self.peek() == Some('u') {
                                        self.pos += 1;
                                        let lo = self.hex4()?;
                                        let cp = 0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00);
                                        out.push(char::from_u32(cp)?);
                                        continue;
                                    }
                                }
                                return None;
                            }
                            out.push(char::from_u32(hi)?);
                        }
                        _ => return None,
                    }
                }
                _ => out.push(c),
            }
        }
    }

    fn hex4(&mut self) -> Option<u32> {
        let mut value: u32 = 0;
        for _ in 0..4 {
            let c = self.peek()?;
            self.pos += 1;
            value = value * 16 + c.to_digit(16)?;
        }
        Some(value)
    }

    fn number(&mut self) -> Option<Json> {
        let start = self.pos;
        if self.peek() == Some('-') {
            self.pos += 1;
        }
        let mut is_float = false;
        while let Some(c) = self.peek() {
            match c {
                '0'..='9' => self.pos += 1,
                '.' | 'e' | 'E' | '+' | '-' => {
                    is_float = true;
                    self.pos += 1;
                }
                _ => break,
            }
        }
        if self.pos == start {
            return None;
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        if !is_float {
            if let Ok(i) = text.parse::<i64>() {
                return Some(Json::Int(i));
            }
        }
        text.parse::<f64>().ok().map(Json::Num)
    }
}

/// miq::Json を json.dumps(ensure_ascii=False) と同じ形式で文字列化する
/// (区切りは ", " / ": "、非 ASCII はそのまま出す)。
pub fn dump_json(value: &Json) -> String {
    let mut out = String::new();
    dump_into(value, &mut out);
    out
}

fn dump_into(value: &Json, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(true) => out.push_str("true"),
        Json::Bool(false) => out.push_str("false"),
        Json::Int(i) => out.push_str(&i.to_string()),
        Json::Num(f) => {
            if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e16 {
                out.push_str(&format!("{f:.1}"));
            } else {
                out.push_str(&f.to_string());
            }
        }
        Json::Str(s) => dump_string(s, out),
        Json::Arr(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                dump_into(item, out);
            }
            out.push(']');
        }
        Json::Obj(pairs) => {
            out.push('{');
            for (i, (key, val)) in pairs.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                dump_string(key, out);
                out.push_str(": ");
                dump_into(val, out);
            }
            out.push('}');
        }
    }
}

fn dump_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static SEQ: AtomicUsize = AtomicUsize::new(0);

    fn temp_path() -> PathBuf {
        let n = SEQ.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir().join(format!("agobot-miq-store-{}-{n}.json", std::process::id()))
    }

    #[test]
    fn parse_and_dump_roundtrip() {
        let text = r#"{"users": {"42": {"grayscale": false, "format": "quote", "font": null, "n": -3, "f": 1.5, "list": [1, "あ"]}}}"#;
        let value = parse_json(text).expect("parse");
        assert_eq!(dump_json(&value), text);
        assert_eq!(parse_json("{"), None);
        assert_eq!(parse_json(""), None);
    }

    #[test]
    fn save_and_reload_prefs() {
        let path = temp_path();
        let mut store = MiqStore::load_from(path.clone());
        // 未設定なら既定値 (format=random / grayscale=true)
        let prefs = store.prefs(42);
        assert_eq!(prefs.format, "random");
        assert!(prefs.grayscale);
        assert!(!store.is_refusing(Some(42)));

        // 変更を保存すると読み直して一致する
        let mut changed = prefs.clone();
        changed.format = "quote".to_string();
        changed.refuse = true;
        assert!(store.save_prefs(42, &changed));
        let reloaded = MiqStore::load_from(path.clone());
        let prefs2 = reloaded.prefs(42);
        assert_eq!(prefs2.format, "quote");
        assert!(prefs2.refuse);
        assert!(reloaded.is_refusing(Some(42)));
        assert!(!reloaded.is_refusing(None));

        // 既定値に戻すとエントリが消える (ファイルに残らない)
        assert!(store.save_prefs(42, &MiqPrefs::default()));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("\"42\""), "text: {text}");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn broken_file_is_quarantined() {
        let path = temp_path();
        std::fs::write(&path, "{not json").unwrap();
        let store = MiqStore::load_from(path.clone());
        assert_eq!(store.prefs(1).format, "random");
        assert!(!path.exists());
        // 退避ファイルができている
        let dir = path.parent().unwrap();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let found = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with(&format!("{name}.broken-"))
            });
        assert!(found);
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with(&format!("{name}.broken-"))
            {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}
