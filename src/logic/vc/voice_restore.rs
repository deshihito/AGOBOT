//! 再起動復旧用スナップショットのメモリストア（voice_restore）。
//!
//! 元: `core/vc/voice_restore.py`（VoiceRestoreStore）と
//! `core/store_flush.py`（DirtyFlushMixin の判定）。
//!
//! 対象外: JSON ファイルの読み書きそのもの（読み込んだデータの
//! クリーニングと、メモリ上の変更・フラッシュ判定までを移植）。
//! flush の実行回数は flush_count で観測できる。

/// セクション名の一覧（この順で初期化される）。
pub const SECTIONS: [&str; 6] = [
    "sessions",
    "music",
    "gvc_rooms",
    "gvc_joins",
    "gvc_text_links",
    "vc_features",
];

/// フラッシュする変更件数の間隔。
pub const FLUSH_EVERY_EVENTS: u32 = 5;
/// フラッシュする時間間隔（秒）。
pub const FLUSH_INTERVAL_SECONDS: f64 = 10.0;

/// 最小限の JSON 値（スナップショットの値）。
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn is_obj(&self) -> bool {
        matches!(self, Json::Obj(_))
    }
}

/// セクション → (キー → エントリ) の順序つきマップ。
type SectionMap = Vec<(String, Vec<(String, Json)>)>;

fn empty_data() -> SectionMap {
    SECTIONS
        .iter()
        .map(|name| (name.to_string(), Vec::new()))
        .collect()
}

/// 読み込んだデータをクリーニングする（_clean_sections）。
/// 既知のセクションだけを残し、各セクションでは dict 値のエントリ
/// だけを残す。未知のセクションは捨てる。
pub fn clean_sections(raw: &Json) -> SectionMap {
    let mut data = empty_data();
    for (name, bucket) in data.iter_mut() {
        if let Some(Json::Obj(entries)) = raw.get(name) {
            for (key, value) in entries {
                if value.is_obj() {
                    bucket.push((key.clone(), value.clone()));
                }
            }
        }
    }
    data
}

/// スナップショットのメモリストア（VoiceRestoreStore の意味論）。
/// 時刻は単調時計を引数で渡す。
pub struct VoiceRestoreStore {
    data: SectionMap,
    dirty: u32,
    last_flush: f64,
    flush_every: u32,
    flush_interval: f64,
    /// flush() が呼ばれた回数（書き込み本体は配線側）。
    pub flush_count: usize,
}

impl VoiceRestoreStore {
    pub fn new(now: f64) -> Self {
        VoiceRestoreStore {
            data: empty_data(),
            dirty: 0,
            last_flush: now,
            flush_every: FLUSH_EVERY_EVENTS,
            flush_interval: FLUSH_INTERVAL_SECONDS,
            flush_count: 0,
        }
    }

    /// 読み込み済みデータから作る。
    pub fn from_cleaned(data: SectionMap, now: f64) -> Self {
        let mut store = VoiceRestoreStore::new(now);
        store.data = data;
        store
    }

    fn bucket_mut(&mut self, section: &str) -> Option<&mut Vec<(String, Json)>> {
        self.data
            .iter_mut()
            .find(|(name, _)| name == section)
            .map(|(_, bucket)| bucket)
    }

    /// flush の実行（判定カウンタのリセットまで。書き込みは配線側）。
    fn flush(&mut self, now: f64) {
        self.dirty = 0;
        self.last_flush = now;
        self.flush_count += 1;
    }

    /// DirtyFlushMixin._mark_dirty。flush したら true。
    fn mark_dirty(&mut self, now: f64) -> bool {
        self.dirty += 1;
        if self.dirty >= self.flush_every || now - self.last_flush >= self.flush_interval {
            self.flush(now);
            true
        } else {
            false
        }
    }

    /// DirtyFlushMixin.maybe_flush。flush したら true。
    pub fn maybe_flush(&mut self, now: f64) -> bool {
        if self.dirty > 0 && now - self.last_flush >= self.flush_interval {
            self.flush(now);
            true
        } else {
            false
        }
    }

    /// セクション全体のコピーを返す。未知のセクションは空。
    pub fn section(&self, name: &str) -> Vec<(String, Json)> {
        self.data
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, bucket)| bucket.clone())
            .unwrap_or_default()
    }

    /// 1 エントリを返す（dict でない値は存在しないものとして扱うが、
    /// このストアの値は構築時点で dict のみ）。
    pub fn get_entry(&self, section: &str, key: &str) -> Option<Json> {
        self.data
            .iter()
            .find(|(n, _)| n == section)?
            .1
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    }

    /// 1 エントリを設定する（set_entry）。value が None なら削除。
    /// 未知のセクションは Err（原本の ValueError 文言）。
    /// 戻り値は flush が起きたかどうか。削除対象が無い場合は
    /// dirty に数えない（原本の早期 return）。
    pub fn set_entry(
        &mut self,
        section: &str,
        key: &str,
        value: Option<Json>,
        now: f64,
    ) -> Result<bool, String> {
        if !SECTIONS.contains(&section) {
            return Err(format!("unknown voice_restore section: {section}"));
        }
        let bucket = self.bucket_mut(section).expect("known section");
        match value {
            None => {
                let Some(pos) = bucket.iter().position(|(k, _)| k == key) else {
                    return Ok(false);
                };
                bucket.remove(pos);
            }
            Some(v) => {
                if let Some(pos) = bucket.iter().position(|(k, _)| k == key) {
                    bucket[pos].1 = v;
                } else {
                    bucket.push((key.to_string(), v));
                }
            }
        }
        Ok(self.mark_dirty(now))
    }

    /// セクション全体を置き換える（set_section）。
    /// dict 値のエントリだけを残す。
    pub fn set_section(
        &mut self,
        name: &str,
        entries: Vec<(String, Json)>,
        now: f64,
    ) -> Result<bool, String> {
        if !SECTIONS.contains(&name) {
            return Err(format!("unknown voice_restore section: {name}"));
        }
        let bucket = self.bucket_mut(name).expect("known section");
        *bucket = entries.into_iter().filter(|(_, v)| v.is_obj()).collect();
        Ok(self.mark_dirty(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(pairs: &[(&str, Json)]) -> Json {
        Json::Obj(
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect(),
        )
    }

    #[test]
    fn sections_and_clean() {
        // Python 原本のオラクル
        assert_eq!(
            SECTIONS,
            [
                "sessions",
                "music",
                "gvc_rooms",
                "gvc_joins",
                "gvc_text_links",
                "vc_features"
            ]
        );
        let raw = obj(&[
            (
                "sessions",
                obj(&[
                    ("a", obj(&[("v", Json::Int(1))])),
                    ("b", Json::Str("bad".into())),
                ]),
            ),
            ("unknown_section", obj(&[("x", obj(&[]))])),
        ]);
        let cleaned = clean_sections(&raw);
        let store = VoiceRestoreStore::from_cleaned(cleaned, 0.0);
        let sessions = store.section("sessions");
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].0, "a");
        assert_eq!(store.section("music"), Vec::new());
        assert_eq!(store.section("nope"), Vec::new());
    }

    #[test]
    fn entry_flow_and_flush_timing() {
        let mut store = VoiceRestoreStore::new(100.0);
        let value = obj(&[("a", Json::Int(2))]);
        // set → get
        assert_eq!(
            store.set_entry("music", "42", Some(value.clone()), 100.0),
            Ok(false)
        );
        assert_eq!(store.get_entry("music", "42"), Some(value));
        // 未知セクションはエラー（原本の文言）
        assert_eq!(
            store.set_entry("nope", "k", Some(obj(&[])), 100.0),
            Err("unknown voice_restore section: nope".to_string())
        );
        assert_eq!(
            store.set_section("nope", vec![], 100.0),
            Err("unknown voice_restore section: nope".to_string())
        );
        // 削除（存在しないキーの削除は dirty に数えない）
        assert_eq!(store.set_entry("music", "42", None, 100.0), Ok(false));
        assert_eq!(store.get_entry("music", "42"), None);
        assert_eq!(store.set_entry("music", "42", None, 100.0), Ok(false));
        assert_eq!(store.flush_count, 0);
        // 5 件の変更で flush（新規ストアで数える）
        let mut store = VoiceRestoreStore::new(100.0);
        for i in 0..5 {
            let flushed = store
                .set_entry("music", &format!("g{i}"), Some(obj(&[])), 100.0)
                .unwrap();
            assert_eq!(flushed, i == 4);
        }
        assert_eq!(store.flush_count, 1);
        // maybe_flush は dirty があって 10 秒経過したときだけ
        store
            .set_entry("music", "x", Some(obj(&[])), 101.0)
            .unwrap();
        assert!(!store.maybe_flush(105.0));
        assert!(store.maybe_flush(111.0));
        assert_eq!(store.flush_count, 2);
        // set_section は dict 値だけ残す（キーは文字列化済み前提）
        store
            .set_section(
                "gvc_rooms",
                vec![
                    ("r1".to_string(), obj(&[("x", Json::Int(1))])),
                    ("r2".to_string(), Json::Str("bad".into())),
                    ("5".to_string(), obj(&[("y", Json::Int(2))])),
                ],
                111.0,
            )
            .unwrap();
        let rooms = store.section("gvc_rooms");
        assert_eq!(rooms.len(), 2);
        assert_eq!(rooms[0].0, "r1");
        assert_eq!(rooms[1].0, "5");
    }
}
