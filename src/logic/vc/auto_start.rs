//! VC 参加時の自動開始（auto_start）の設定解釈と開始計画。
//!
//! 元: `core/vc/auto_start.py`。
//!
//! 対象外: セッションの取得（VoiceSessionManager）と各機能の開始実行、
//! 設定の保存（guild_settings への書き込み）。復旧中の抑止は呼び出し側の
//! フラグ管理に委ね、ここでは設定と計画の純粋部だけを持つ。

use std::collections::{HashMap, HashSet};

/// guild_settings のセクション名。
pub const VC_AUTO_START_SECTION: &str = "vc_auto_start";

/// 自動開始の対象機能（設定キー, 表示名, セッション機能名）。開始順はこの並び。
pub const AUTO_START_FEATURES: [(&str, &str, &str); 4] = [
    ("tts", "読み上げ", "tts"),
    ("transcribe", "文字起こし", "transcribe"),
    ("music_panel", "ミュージックパネル", "music"),
    ("global", "グローバルVC", "global"),
];

/// 自前で開始した控えの有効期間（秒）。
pub const SELF_STARTED_TTL: f64 = 60.0;

/// 機能キーの表示名。
pub fn feature_label(key: &str) -> Option<&'static str> {
    AUTO_START_FEATURES
        .iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, label, _)| *label)
}

/// 機能キーのセッション機能名。
pub fn session_feature_of(key: &str) -> Option<&'static str> {
    AUTO_START_FEATURES
        .iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, _, f)| *f)
}

/// 設定ストアの生値（bool / 文字列 / その他）。
#[derive(Debug, Clone, PartialEq)]
pub enum RawSetting {
    Bool(bool),
    Text(String),
    Other,
}

/// 解釈済みの自動開始設定（get_vc_auto_start_settings の戻り値）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AutoStartSettings {
    pub tts: bool,
    pub transcribe: bool,
    pub music_panel: bool,
    pub global: bool,
    pub global_room: Option<String>,
    pub global_password: Option<String>,
}

impl AutoStartSettings {
    /// 機能キーが ON か。
    pub fn enabled(&self, key: &str) -> bool {
        match key {
            "tts" => self.tts,
            "transcribe" => self.transcribe,
            "music_panel" => self.music_panel,
            "global" => self.global,
            _ => false,
        }
    }
}

/// 生の設定 dict を解釈する（get_vc_auto_start_settings）。
/// bool 以外の値は OFF 扱い。dict でない場合は全て既定値。
pub fn parse_auto_start_settings(raw: Option<&[(String, RawSetting)]>) -> AutoStartSettings {
    let mut settings = AutoStartSettings::default();
    let Some(raw) = raw else { return settings };
    let get = |key: &str| raw.iter().find(|(k, _)| k == key).map(|(_, v)| v);
    let flag = |key: &str| matches!(get(key), Some(RawSetting::Bool(true)));
    settings.tts = flag("tts");
    settings.transcribe = flag("transcribe");
    settings.music_panel = flag("music_panel");
    settings.global = flag("global");
    settings.global_room = match get("global_room") {
        Some(RawSetting::Text(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
        _ => None,
    };
    settings.global_password = match get("global_password") {
        Some(RawSetting::Text(s)) if !s.is_empty() => Some(s.clone()),
        _ => None,
    };
    settings
}

/// 開始すべき機能と、設定は ON でも開始できない機能（理由つき）を返す
/// （plan_auto_start）。既に有効な機能は冪等にスキップする。
/// ただしミュージックパネルは音楽セッション上の UI なので、
/// 「開始済み」判定から外す（原本の規則）。
pub fn plan_auto_start(
    settings: &AutoStartSettings,
    active_session_features: &HashSet<&str>,
) -> (Vec<String>, Vec<(String, String)>) {
    let mut start = Vec::new();
    let mut skipped = Vec::new();
    for (key, _label, session_feature) in AUTO_START_FEATURES {
        if !settings.enabled(key) {
            continue;
        }
        if key != "music_panel" && active_session_features.contains(session_feature) {
            continue;
        }
        if key == "global" && settings.global_room.is_none() {
            skipped.push((key.to_string(), "ルーム名が未設定".to_string()));
            continue;
        }
        start.push(key.to_string());
    }
    (start, skipped)
}

/// 自前で開始した機能の控え（note_self_started / _consume_self_started）。
/// 二重投稿を防ぐために使う。時刻は単調時計を引数で渡す。
#[derive(Debug, Default)]
pub struct SelfStartedNotes {
    notes: HashMap<i64, (String, f64)>,
}

impl SelfStartedNotes {
    pub fn new() -> Self {
        Self::default()
    }

    /// 開始したことを記録する。
    pub fn note(&mut self, guild_id: i64, key: &str, now: f64) {
        self.notes.insert(guild_id, (key.to_string(), now));
    }

    /// 控えがあれば消費して true を返す。キーが違う・期限切れなら
    /// 消費せず false（原本は期限切れでも控えを消さない）。
    pub fn consume(&mut self, guild_id: i64, key: &str, now: f64) -> bool {
        let Some((noted_key, noted_at)) = self.notes.get(&guild_id) else {
            return false;
        };
        if noted_key != key || now - noted_at > SELF_STARTED_TTL {
            return false;
        }
        self.notes.remove(&guild_id);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(pairs: &[(&str, RawSetting)]) -> Vec<(String, RawSetting)> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect()
    }

    #[test]
    fn features_table() {
        // Python 原本のオラクル
        let table: Vec<(&str, &str, &str)> = AUTO_START_FEATURES.to_vec();
        assert_eq!(
            table,
            [
                ("tts", "読み上げ", "tts"),
                ("transcribe", "文字起こし", "transcribe"),
                ("music_panel", "ミュージックパネル", "music"),
                ("global", "グローバルVC", "global"),
            ]
        );
        assert_eq!(feature_label("global"), Some("グローバルVC"));
        assert_eq!(session_feature_of("music_panel"), Some("music"));
    }

    #[test]
    fn settings_parsing() {
        // Python 原本のオラクル
        let s = parse_auto_start_settings(Some(&raw(&[
            ("tts", RawSetting::Bool(true)),
            ("transcribe", RawSetting::Bool(false)),
            ("global", RawSetting::Bool(false)),
            ("global_room", RawSetting::Text(" 部屋 ".into())),
            ("global_password", RawSetting::Text("pw".into())),
        ])));
        assert!(s.tts);
        assert!(!s.transcribe);
        assert!(!s.music_panel);
        assert!(!s.global);
        assert_eq!(s.global_room.as_deref(), Some("部屋"));
        assert_eq!(s.global_password.as_deref(), Some("pw"));
        // bool 以外は OFF、空白だけのルーム名は None
        let s2 = parse_auto_start_settings(Some(&raw(&[
            ("tts", RawSetting::Text("yes".into())),
            ("global_room", RawSetting::Text("   ".into())),
            ("global_password", RawSetting::Text(String::new())),
        ])));
        assert_eq!(s2, AutoStartSettings::default());
        // dict でない場合も既定値
        assert_eq!(
            parse_auto_start_settings(None),
            AutoStartSettings::default()
        );
    }

    #[test]
    fn plan_cases() {
        // Python 原本のオラクル
        let all_on = AutoStartSettings {
            tts: true,
            transcribe: true,
            music_panel: true,
            global: true,
            global_room: Some("部屋".into()),
            global_password: None,
        };
        let active: HashSet<&str> = ["tts"].into_iter().collect();
        let (start, skipped) = plan_auto_start(&all_on, &active);
        assert_eq!(start, ["transcribe", "music_panel", "global"]);
        assert!(skipped.is_empty());
        // ルーム名が無ければ global は理由つきでスキップ
        let no_room = AutoStartSettings {
            global_room: None,
            ..all_on.clone()
        };
        let (start, skipped) = plan_auto_start(&no_room, &HashSet::new());
        assert_eq!(start, ["tts", "transcribe", "music_panel"]);
        assert_eq!(
            skipped,
            [("global".to_string(), "ルーム名が未設定".to_string())]
        );
        // 全 OFF は空
        let (start, skipped) = plan_auto_start(&AutoStartSettings::default(), &HashSet::new());
        assert!(start.is_empty());
        assert!(skipped.is_empty());
        // music_panel は music が有効でも開始対象に残る
        let active_music: HashSet<&str> = ["music"].into_iter().collect();
        let (start, _) = plan_auto_start(&all_on, &active_music);
        assert!(start.contains(&"music_panel".to_string()));
    }

    #[test]
    fn self_started_notes() {
        let mut notes = SelfStartedNotes::new();
        assert!(!notes.consume(1, "tts", 100.0));
        notes.note(1, "tts", 100.0);
        assert!(!notes.consume(1, "music_panel", 100.0)); // キーが違う
        assert!(notes.consume(1, "tts", 159.9));
        assert!(!notes.consume(1, "tts", 159.9)); // 消費済み
        notes.note(2, "tts", 100.0);
        assert!(!notes.consume(2, "tts", 160.1)); // TTL 切れ
    }
}
