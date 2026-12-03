//! JSON ストア共通の保存基盤（dirty/flush 制御＋原子差し替え書き込み）。
//! 元: core/store_flush.py（DirtyFlushMixin）と各ストアの flush() 実装
//! （代表: core/game/lottery.py の LotteryStore.flush）、
//! 読み取りの移行意味論は core/support/data_paths.py。
//!
//! Python 版との対応:
//! - `DirtyFlush` が DirtyFlushMixin の `_mark_dirty` / `maybe_flush` の
//!   判定だけを担う。Python 版は判定の中で `self.flush()` を呼ぶが、
//!   Rust 版は「flush が必要か」を返し、実際の保存は `JsonStore::flush`
//!   （または呼び出し側）が行う。
//! - フラッシュ間隔の既定値は各ストア共通の FLUSH_EVERY_EVENTS=20 /
//!   FLUSH_INTERVAL_SECONDS=60.0（game_restore だけ 5 / 10.0 を使う）。
//! - 保存形式は `json.dumps(payload, ensure_ascii=False)`（区切りは
//!   Python 既定の ", " / ": "）で、書き込みは `<path>.tmp` へ書いてから
//!   replace する原子差し替え（LotteryStore.flush と同じ手順）。
//!
//! 既知の差分:
//! - 時刻は `time.monotonic()` 相当として `Instant` を使う。テスト用に
//!   時刻を引数で渡す `*_at` 版を用意している。
//! - Python 版 flush は書き込み失敗をログに残して握りつぶす。Rust 版も
//!   パニックはせず、成功可否を bool で返す（失敗は tracing に残す）。

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::logic::support::common::{parse_json, Json};

/// 各ストア共通のフラッシュ既定値（FLUSH_EVERY_EVENTS）。
pub const DEFAULT_FLUSH_EVERY: usize = 20;
/// 各ストア共通のフラッシュ既定値（FLUSH_INTERVAL_SECONDS）。
pub const DEFAULT_FLUSH_INTERVAL: Duration = Duration::from_secs(60);

/// DirtyFlushMixin の判定部分。`_dirty` / `_last_flush` / `_flush_every` /
/// `_flush_interval` を保持する。
#[derive(Debug, Clone)]
pub struct DirtyFlush {
    dirty: usize,
    last_flush: Instant,
    flush_every: usize,
    flush_interval: Duration,
}

impl DirtyFlush {
    /// Python 版の初期化（`_flush_every = max(1, int(flush_every))`）と同じ。
    pub fn new(flush_every: usize, flush_interval: Duration) -> Self {
        Self::new_at(flush_every, flush_interval, Instant::now())
    }

    pub fn new_at(flush_every: usize, flush_interval: Duration, now: Instant) -> Self {
        DirtyFlush {
            dirty: 0,
            last_flush: now,
            flush_every: flush_every.max(1),
            flush_interval,
        }
    }

    /// 既定値（20件 / 60秒）で作る。
    pub fn with_defaults() -> Self {
        Self::new(DEFAULT_FLUSH_EVERY, DEFAULT_FLUSH_INTERVAL)
    }

    /// 未保存の変更件数（`_dirty`）。
    pub fn dirty(&self) -> usize {
        self.dirty
    }

    /// `_mark_dirty` の判定。変更を1件数え、flush すべきなら true を返す。
    /// true のとき呼び出し側は flush すること（flush は dirty を 0 に戻す）。
    pub fn mark_dirty(&mut self) -> bool {
        self.mark_dirty_at(Instant::now())
    }

    pub fn mark_dirty_at(&mut self, now: Instant) -> bool {
        self.dirty += 1;
        self.dirty >= self.flush_every || now.duration_since(self.last_flush) >= self.flush_interval
    }

    /// `maybe_flush` の判定。dirty があり、間隔を過ぎていれば true。
    pub fn maybe_flush_due(&self) -> bool {
        self.maybe_flush_due_at(Instant::now())
    }

    pub fn maybe_flush_due_at(&self, now: Instant) -> bool {
        self.dirty > 0 && now.duration_since(self.last_flush) >= self.flush_interval
    }

    /// flush 実行後の後片付け（Python 版 flush が `_dirty = 0` と
    /// `_last_flush = time.monotonic()` を保存前に行うのと同じ）。
    pub fn reset(&mut self) {
        self.reset_at(Instant::now())
    }

    pub fn reset_at(&mut self, now: Instant) {
        self.dirty = 0;
        self.last_flush = now;
    }
}

/// Python の `json.dumps(value, ensure_ascii=False)` と同じ文字列化
/// （logic 層の dump_json に委譲）。
pub fn dump_compact(value: &Json) -> String {
    crate::logic::support::common::dump_json(value)
}

/// Python の `json.dump(value, indent=2, sort_keys=True,
/// ensure_ascii=False)` と同じ文字列化（bot_kv の _write_file 用）。
/// キーは全階層でソートし、空の dict/list は `{}` / `[]` の1行表記。
pub fn dump_pretty_sorted(value: &Json) -> String {
    let mut out = String::new();
    dump_pretty_into(value, 0, &mut out);
    out
}

fn dump_scalar(value: &Json, out: &mut String) -> bool {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Int(n) => out.push_str(&n.to_string()),
        Json::Num(n) => {
            // logic 層 dump_json と同じ規則（Python の float repr 近似）。
            if n.fract() == 0.0 && n.abs() < 1e15 {
                out.push_str(&format!("{n:.1}"));
            } else {
                out.push_str(&format!("{n}"));
            }
        }
        Json::Str(s) => dump_json_string(s, out),
        _ => return false,
    }
    true
}

fn dump_json_string(s: &str, out: &mut String) {
    // logic 層 dump_json_string と同じエスケープ（ensure_ascii=False）。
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

fn dump_pretty_into(value: &Json, depth: usize, out: &mut String) {
    match value {
        Json::Arr(items) if !items.is_empty() => {
            let inner_indent = "  ".repeat(depth + 1);
            let outer_indent = "  ".repeat(depth);
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push('\n');
                out.push_str(&inner_indent);
                dump_pretty_into(item, depth + 1, out);
            }
            out.push('\n');
            out.push_str(&outer_indent);
            out.push(']');
        }
        Json::Obj(pairs) if !pairs.is_empty() => {
            let mut sorted: Vec<&(String, Json)> = pairs.iter().collect();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            let inner_indent = "  ".repeat(depth + 1);
            let outer_indent = "  ".repeat(depth);
            out.push('{');
            for (i, (key, item)) in sorted.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push('\n');
                out.push_str(&inner_indent);
                dump_json_string(key, out);
                out.push_str(": ");
                dump_pretty_into(item, depth + 1, out);
            }
            out.push('\n');
            out.push_str(&outer_indent);
            out.push('}');
        }
        Json::Arr(_) => out.push_str("[]"),
        Json::Obj(_) => out.push_str("{}"),
        _ => {
            dump_scalar(value, out);
        }
    }
}

/// data_paths.read_json と同じ: JSON ファイルを読む。無い・壊れている・
/// 読めない場合は None。
pub fn read_json_file(path: &Path) -> Option<Json> {
    let text = fs::read_to_string(path).ok()?;
    parse_json(&text)
}

/// Python の `Path.with_suffix(path.suffix + ".tmp")` 相当の作業パス
/// （例: lottery.json → lottery.json.tmp）。
pub fn tmp_path_for(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    path.with_file_name(format!("{name}.tmp"))
}

/// テキストを `<path>.tmp` 経由で原子的に書き出す（各ストアの flush の
/// 書き込み手順）。親ディレクトリは必要なら作る（mkdir(parents=True)）。
pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let tmp = tmp_path_for(path);
    {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(text.as_bytes())?;
    }
    fs::rename(&tmp, path)
}

/// 状態（Json）＋保存先＋DirtyFlush を束ねた共通ストア。
/// 各機能の Store は、この上に状態の整形（_clean_state 等）を載せる。
pub struct JsonStore {
    path: PathBuf,
    state: Json,
    flush: DirtyFlush,
}

impl JsonStore {
    /// 既定のフラッシュ設定で、ファイルがあれば読み込んで作る。
    /// 読めなければ空の dict から始める（各ストアの _load と同じ）。
    pub fn load(path: PathBuf) -> Self {
        Self::load_with(path, DirtyFlush::with_defaults())
    }

    pub fn load_with(path: PathBuf, flush: DirtyFlush) -> Self {
        let state = read_json_file(&path).unwrap_or_else(|| Json::Obj(Vec::new()));
        JsonStore { path, state, flush }
    }

    /// data_paths.load_migrated の意味論で読み込む: 正規パスが正で、
    /// 読めない場合だけ stray（旧保存先）を初回移行として読む。
    /// 正規があり stray もある場合は stray を無視する（警告は呼び出し側
    /// の責務として `LoadOutcome` の流儀に合わせ、ここでは tracing に残す）。
    /// 環境変数等で保存先が指定されている場合は stray を渡さないこと
    /// （Python 版も既定パスのときだけ移行読み取りを行う）。
    pub fn load_migrated(path: PathBuf, stray: Option<&Path>) -> Self {
        // 判定は logic 層の data_paths.load_migrated と同じ意味論だが、
        // あちらは専用の Json 型で動くため、ここでは同じ規則を
        // common::Json で直接適用する。
        let canonical = read_json_file(&path);
        let state = match canonical {
            Some(value) => {
                if let Some(s) = stray {
                    if s != path.as_path() && read_json_file(s).is_some() {
                        tracing::warn!(
                            "data_paths: 旧保存先 {} にデータが残っていますが、正規保存先 {} が存在するため無視します",
                            s.display(),
                            path.display()
                        );
                    }
                }
                value
            }
            None => match stray {
                Some(s) if s != path.as_path() => {
                    read_json_file(s).unwrap_or_else(|| Json::Obj(Vec::new()))
                }
                _ => Json::Obj(Vec::new()),
            },
        };
        JsonStore {
            path,
            state,
            flush: DirtyFlush::with_defaults(),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn state(&self) -> &Json {
        &self.state
    }

    /// 状態を変更し、_mark_dirty の判定で必要なら即 flush する。
    pub fn update(&mut self, change: impl FnOnce(&mut Json)) {
        change(&mut self.state);
        self.mark_dirty();
    }

    /// 変更を1件数える。flush が必要になればその場で行う。
    pub fn mark_dirty(&mut self) {
        if self.flush.mark_dirty() {
            self.flush();
        }
    }

    /// 間隔を過ぎていれば flush する（maybe_flush）。
    pub fn maybe_flush(&mut self) {
        if self.flush.maybe_flush_due() {
            self.flush();
        }
    }

    pub fn dirty(&self) -> usize {
        self.flush.dirty()
    }

    /// 状態をファイルへ保存する。Python 版 flush と同じく、カウンタの
    /// リセットは保存の成否に関わらず先に行う。失敗はログに残し、
    /// パニックせず false を返す。
    pub fn flush(&mut self) -> bool {
        let payload = self.state.clone();
        self.flush.reset();
        match write_atomic(&self.path, &dump_compact(&payload)) {
            Ok(()) => true,
            Err(error) => {
                tracing::error!(
                    "状態の保存に失敗しました path={}: {}",
                    self.path.display(),
                    error
                );
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn obj(pairs: Vec<(&str, Json)>) -> Json {
        Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    fn temp_dir(tag: &str) -> PathBuf {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "agobot_json_store_{}_{}_{}",
            std::process::id(),
            tag,
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn dirty_flush_triggers_on_count() {
        let t0 = Instant::now();
        let mut flush = DirtyFlush::new_at(20, Duration::from_secs(60), t0);
        for _ in 0..19 {
            assert!(!flush.mark_dirty_at(t0));
        }
        assert!(flush.mark_dirty_at(t0));
        assert_eq!(flush.dirty(), 20);
    }

    #[test]
    fn dirty_flush_triggers_on_interval() {
        let t0 = Instant::now();
        let mut flush = DirtyFlush::new_at(20, Duration::from_secs(60), t0);
        let later = t0 + Duration::from_secs(61);
        assert!(flush.mark_dirty_at(later));
    }

    #[test]
    fn dirty_flush_every_is_clamped_to_one() {
        let t0 = Instant::now();
        let mut flush = DirtyFlush::new_at(0, Duration::from_secs(60), t0);
        assert!(flush.mark_dirty_at(t0));
    }

    #[test]
    fn maybe_flush_needs_dirty_and_interval() {
        let t0 = Instant::now();
        let mut flush = DirtyFlush::new_at(20, Duration::from_secs(60), t0);
        let later = t0 + Duration::from_secs(61);
        assert!(!flush.maybe_flush_due_at(later));
        flush.mark_dirty_at(t0);
        assert!(!flush.maybe_flush_due_at(t0 + Duration::from_secs(59)));
        assert!(flush.maybe_flush_due_at(later));
        flush.reset_at(later);
        assert_eq!(flush.dirty(), 0);
        assert!(!flush.maybe_flush_due_at(later + Duration::from_secs(61)));
    }

    #[test]
    fn pretty_sorted_matches_python_dump() {
        // Python 実物（storage.py の _write_file）の出力と一致すること。
        let value = obj(vec![
            (
                "muted",
                obj(vec![
                    ("zzz", Json::Bool(true)),
                    (
                        "ユーザー",
                        Json::Arr(vec![
                            Json::Int(1),
                            Json::Num(2.5),
                            Json::Str("x\ny".to_string()),
                        ]),
                    ),
                    ("123", obj(vec![("a", Json::Int(1))])),
                ]),
            ),
            ("empty_obj", obj(vec![])),
            ("empty_arr", Json::Arr(vec![])),
        ]);
        let expected = concat!(
            "{\n",
            "  \"empty_arr\": [],\n",
            "  \"empty_obj\": {},\n",
            "  \"muted\": {\n",
            "    \"123\": {\n",
            "      \"a\": 1\n",
            "    },\n",
            "    \"zzz\": true,\n",
            "    \"ユーザー\": [\n",
            "      1,\n",
            "      2.5,\n",
            "      \"x\\ny\"\n",
            "    ]\n",
            "  }\n",
            "}"
        );
        assert_eq!(dump_pretty_sorted(&value), expected);
    }

    #[test]
    fn compact_dump_matches_python_dumps() {
        let value = obj(vec![
            ("a", Json::Int(1)),
            ("b", Json::Str("あ".to_string())),
        ]);
        assert_eq!(dump_compact(&value), "{\"a\": 1, \"b\": \"あ\"}");
    }

    #[test]
    fn write_atomic_replaces_and_leaves_no_tmp() {
        let dir = temp_dir("atomic");
        let path = dir.join("sub").join("lottery.json");
        write_atomic(&path, "{\"a\": 1}").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"a\": 1}");
        assert!(!tmp_path_for(&path).exists());
        write_atomic(&path, "{\"a\": 2}").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"a\": 2}");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn tmp_path_appends_tmp_after_suffix() {
        assert_eq!(
            tmp_path_for(Path::new("/x/lottery.json")),
            PathBuf::from("/x/lottery.json.tmp")
        );
    }

    #[test]
    fn read_json_file_missing_or_broken_is_none() {
        let dir = temp_dir("read");
        assert!(read_json_file(&dir.join("nope.json")).is_none());
        let broken = dir.join("broken.json");
        fs::write(&broken, "{not json").unwrap();
        assert!(read_json_file(&broken).is_none());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn store_flushes_after_twenty_updates() {
        let dir = temp_dir("store");
        let path = dir.join("state.json");
        let mut store = JsonStore::load(path.clone());
        for i in 0..19 {
            store.update(|state| {
                if let Json::Obj(pairs) = state {
                    pairs.push((format!("k{i}"), Json::Int(i)));
                }
            });
            assert!(!path.exists());
        }
        store.update(|state| {
            if let Json::Obj(pairs) = state {
                pairs.push(("k19".to_string(), Json::Int(19)));
            }
        });
        assert!(path.exists());
        let loaded = read_json_file(&path).unwrap();
        assert_eq!(loaded.get("k19"), Some(&Json::Int(19)));
        assert_eq!(store.dirty(), 0);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn store_explicit_flush_and_reload() {
        let dir = temp_dir("reload");
        let path = dir.join("state.json");
        let mut store = JsonStore::load(path.clone());
        store.update(|state| {
            if let Json::Obj(pairs) = state {
                pairs.push(("name".to_string(), Json::Str("値".to_string())));
            }
        });
        assert!(store.flush());
        // Python の json.dumps 形式（", " / ": " 区切り）で書かれる。
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"name\": \"値\"}");
        let reloaded = JsonStore::load(path.clone());
        assert_eq!(
            reloaded.state().get("name"),
            Some(&Json::Str("値".to_string()))
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn store_load_migrated_prefers_canonical_then_stray() {
        let dir = temp_dir("migrated");
        let canonical = dir.join("data").join("state.json");
        let stray = dir.join("core").join("data").join("state.json");
        fs::create_dir_all(stray.parent().unwrap()).unwrap();
        fs::write(&stray, "{\"from\": \"stray\"}").unwrap();
        // 正規が無ければ stray を初回移行として読む。
        let store = JsonStore::load_migrated(canonical.clone(), Some(&stray));
        assert_eq!(
            store.state().get("from"),
            Some(&Json::Str("stray".to_string()))
        );
        // 正規があればそちらが正。
        fs::create_dir_all(canonical.parent().unwrap()).unwrap();
        fs::write(&canonical, "{\"from\": \"canonical\"}").unwrap();
        let store = JsonStore::load_migrated(canonical.clone(), Some(&stray));
        assert_eq!(
            store.state().get("from"),
            Some(&Json::Str("canonical".to_string()))
        );
        fs::remove_dir_all(&dir).ok();
    }
}
