//! VC 参加時の自動開始の設定解釈と開始計画。
//! 元: core/vc/auto_start.py（設定取得・plan_auto_start・二重投稿防止の控え）
//!     core/support/vc_auto_start.py（設定パネルの表示文面）
//!
//! セッション開始の実行・パネル配線は対象外。設定の掃除、開始すべき
//! 機能の決定、ステータス文面だけを移植する。

use std::collections::{HashMap, HashSet};

/// guild_settings のセクション名（原本 VC_AUTO_START_SECTION）。
pub const VC_AUTO_START_SECTION: &str = "vc_auto_start";

/// (設定キー, 表示名, セッション機能名)。開始順はこの並び（原本
/// AUTO_START_FEATURES）。
pub const AUTO_START_FEATURES: [(&str, &str, &str); 4] = [
    ("tts", "読み上げ", "tts"),
    ("transcribe", "文字起こし", "transcribe"),
    ("music_panel", "ミュージックパネル", "music"),
    ("global", "グローバルVC", "global"),
];

/// 設定キーの表示名（原本 FEATURE_LABELS）。未知のキーは None。
pub fn feature_label(key: &str) -> Option<&'static str> {
    AUTO_START_FEATURES
        .iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, label, _)| *label)
}

/// 設定キーのセッション機能名（原本 SESSION_FEATURE_OF）。
pub fn session_feature_of(key: &str) -> Option<&'static str> {
    AUTO_START_FEATURES
        .iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, _, f)| *f)
}

/// 生の設定値（型判定の再現用）。
#[derive(Debug, Clone, Default, PartialEq)]
pub enum RawScalar {
    Bool(bool),
    Text(String),
    Other,
    #[default]
    Missing,
}

/// store から読んだままの自動開始設定。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AutoStartRaw {
    pub tts: RawScalar,
    pub transcribe: RawScalar,
    pub music_panel: RawScalar,
    pub global: RawScalar,
    pub global_room: RawScalar,
    pub global_password: RawScalar,
}

/// 掃除済みの自動開始設定（Python 版 get_vc_auto_start_settings の結果）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AutoStartSettings {
    pub tts: bool,
    pub transcribe: bool,
    pub music_panel: bool,
    pub global: bool,
    pub global_room: Option<String>,
    pub global_password: Option<String>,
}

impl AutoStartSettings {
    pub fn get(&self, key: &str) -> bool {
        match key {
            "tts" => self.tts,
            "transcribe" => self.transcribe,
            "music_panel" => self.music_panel,
            "global" => self.global,
            _ => false,
        }
    }
}

fn raw_bool(raw: &RawScalar) -> bool {
    // Python 版: raw.get(key) が bool のときだけその値、それ以外は False。
    matches!(raw, RawScalar::Bool(true))
}

/// 設定を掃除する（Python 版 get_vc_auto_start_settings）。
/// ルーム名は前後の空白を落として空なら None、パスワードは空文字なら
/// None（strip はしない）という原本の非対称も再現する。
pub fn get_vc_auto_start_settings(raw: &AutoStartRaw) -> AutoStartSettings {
    let room = match &raw.global_room {
        RawScalar::Text(text) if !text.trim().is_empty() => Some(text.trim().to_string()),
        _ => None,
    };
    let password = match &raw.global_password {
        RawScalar::Text(text) if !text.is_empty() => Some(text.clone()),
        _ => None,
    };
    AutoStartSettings {
        tts: raw_bool(&raw.tts),
        transcribe: raw_bool(&raw.transcribe),
        music_panel: raw_bool(&raw.music_panel),
        global: raw_bool(&raw.global),
        global_room: room,
        global_password: password,
    }
}

/// 開始すべき機能と、設定は ON でも開始できない機能（理由つき）を返す
/// （Python 版 plan_auto_start）。既に有効な機能は冪等にスキップする
/// （開始リストにも理由にも入れない）。ただしミュージックパネルは
/// 音楽セッション上の UI なので、音楽が有効でも「開始済み」とは限らず
/// スキップしない（二重投稿は SelfStarted 側で防ぐ）。
pub fn plan_auto_start(
    settings: &AutoStartSettings,
    active_session_features: &HashSet<&str>,
) -> (Vec<&'static str>, Vec<(&'static str, &'static str)>) {
    let mut start = Vec::new();
    let mut skipped = Vec::new();
    for (key, _label, session_feature) in AUTO_START_FEATURES {
        if !settings.get(key) {
            continue;
        }
        if key != "music_panel" && active_session_features.contains(session_feature) {
            continue;
        }
        if key == "global" && settings.global_room.is_none() {
            skipped.push((key, "ルーム名が未設定"));
            continue;
        }
        start.push(key);
    }
    (start, skipped)
}

/// 自前でパネルを出した直後の二重投稿を防ぐ控え（原本 _SELF_STARTED）。
/// 時刻は monotonic 秒を注入する。
#[derive(Debug, Default)]
pub struct SelfStarted {
    entries: HashMap<i64, (String, f64)>,
}

/// 控えの有効期間（秒、原本 _SELF_STARTED_TTL）。
pub const SELF_STARTED_TTL: f64 = 60.0;

impl SelfStarted {
    pub fn new() -> Self {
        Self::default()
    }
    /// その機能を開始した側が自分で表示まで済ませたことを記録する。
    pub fn note_self_started(&mut self, guild_id: i64, key: &str, now: f64) {
        self.entries.insert(guild_id, (key.to_string(), now));
    }
    /// 記録があれば消費して true。キー不一致・期限切れは false で、
    /// その場合は記録を消さない（原本 _consume_self_started）。
    pub fn consume_self_started(&mut self, guild_id: i64, key: &str, now: f64) -> bool {
        let Some((noted_key, noted_at)) = self.entries.get(&guild_id) else {
            return false;
        };
        if noted_key != key || (now - noted_at) > SELF_STARTED_TTL {
            return false;
        }
        self.entries.remove(&guild_id);
        true
    }
}

/// パネルのステータス文面（support/vc_auto_start.py の _status_text）。
pub fn status_text(settings: &AutoStartSettings) -> String {
    let mut lines: Vec<String> = AUTO_START_FEATURES
        .iter()
        .map(|(key, label, _)| {
            format!(
                "{label}: **{}**",
                if settings.get(key) { "ON" } else { "OFF" }
            )
        })
        .collect();
    lines.push(format!(
        "GVCルーム: {}",
        settings.global_room.as_deref().unwrap_or("未設定")
    ));
    lines.join("\n")
}

/// トグルボタンのラベル（support/vc_auto_start.py の ToggleButton）。
pub fn toggle_label(label: &str, enabled: bool) -> String {
    format!("{label}: {}", if enabled { "ON" } else { "OFF" })
}

/// パネルの見出し（support/vc_auto_start.py の _build）。
pub fn panel_head(notice: Option<&str>) -> String {
    let head = "## VC参加時の自動開始\nボットがVCに参加した時に、オンの機能を自動で開始します。";
    match notice {
        Some(notice) => format!("{notice}\n\n{head}"),
        None => head.to_string(),
    }
}

/// ルーム設定モーダルの保存値（support/vc_auto_start.py の on_submit）。
/// ルーム名は strip して空なら None、パスワードはそのまま（空は None）。
pub fn modal_room_values(
    room_input: &str,
    password_input: &str,
) -> (Option<String>, Option<String>) {
    let room = {
        let stripped = room_input.trim();
        if stripped.is_empty() {
            None
        } else {
            Some(stripped.to_string())
        }
    };
    let password = if password_input.is_empty() {
        None
    } else {
        Some(password_input.to_string())
    };
    (room, password)
}

/// トグル保存後の通知文（support/vc_auto_start.py の callback）。
pub fn toggle_notice(label_with_state: &str, enabled: bool) -> String {
    let base = label_with_state
        .split(':')
        .next()
        .unwrap_or(label_with_state);
    format!(
        "{base}の自動開始を{}にしました。",
        if enabled { "オン" } else { "オフ" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(pairs: &[(&str, RawScalar)]) -> AutoStartRaw {
        let mut raw = AutoStartRaw::default();
        for (key, value) in pairs {
            match *key {
                "tts" => raw.tts = value.clone(),
                "transcribe" => raw.transcribe = value.clone(),
                "music_panel" => raw.music_panel = value.clone(),
                "global" => raw.global = value.clone(),
                "global_room" => raw.global_room = value.clone(),
                "global_password" => raw.global_password = value.clone(),
                _ => {}
            }
        }
        raw
    }

    #[test]
    fn settings_cleaning_matches_python() {
        // オラクル（原本実行）で採取した4ケース。
        let s = get_vc_auto_start_settings(&raw(&[]));
        assert_eq!(s, AutoStartSettings::default());
        let s = get_vc_auto_start_settings(&raw(&[
            ("tts", RawScalar::Bool(true)),
            ("transcribe", RawScalar::Other), // int 1 は bool でないので False
            ("music_panel", RawScalar::Text("yes".into())),
            ("global", RawScalar::Bool(true)),
            ("global_room", RawScalar::Text("  room1  ".into())),
            ("global_password", RawScalar::Text("pw".into())),
        ]));
        assert!(s.tts && !s.transcribe && !s.music_panel && s.global);
        assert_eq!(s.global_room.as_deref(), Some("room1"));
        assert_eq!(s.global_password.as_deref(), Some("pw"));
        let s = get_vc_auto_start_settings(&raw(&[
            ("global_room", RawScalar::Text("   ".into())),
            ("global_password", RawScalar::Text(String::new())),
        ]));
        assert_eq!(s.global_room, None);
        assert_eq!(s.global_password, None);
    }

    #[test]
    fn plan_matches_python() {
        let full = AutoStartSettings {
            tts: true,
            transcribe: true,
            music_panel: true,
            global: true,
            global_room: Some("r".into()),
            global_password: None,
        };
        // オラクル（原本実行）で採取した5ケース。
        let (start, skipped) = plan_auto_start(&full, &HashSet::new());
        assert_eq!(start, vec!["tts", "transcribe", "music_panel", "global"]);
        assert!(skipped.is_empty());
        // tts が有効でも music_panel は開始対象のまま（パネル例外）。
        let active: HashSet<&str> = ["tts", "music"].into_iter().collect();
        let (start, _) = plan_auto_start(&full, &active);
        assert_eq!(start, vec!["transcribe", "music_panel", "global"]);
        // ルーム未設定の global は理由つきでスキップ。
        let no_room = AutoStartSettings {
            global_room: None,
            ..full.clone()
        };
        let (start, skipped) = plan_auto_start(&no_room, &HashSet::new());
        assert_eq!(start, vec!["tts", "transcribe", "music_panel"]);
        assert_eq!(skipped, vec![("global", "ルーム名が未設定")]);
        // 全 OFF なら何もしない。
        let (start, skipped) = plan_auto_start(&AutoStartSettings::default(), &HashSet::new());
        assert!(start.is_empty() && skipped.is_empty());
        // transcribe が OFF なら有効集合にあっても無関係。
        let off = AutoStartSettings {
            transcribe: false,
            ..full.clone()
        };
        let active: HashSet<&str> = ["transcribe"].into_iter().collect();
        let (start, _) = plan_auto_start(&off, &active);
        assert_eq!(start, vec!["tts", "music_panel", "global"]);
    }

    #[test]
    fn self_started_ttl() {
        let mut state = SelfStarted::new();
        assert!(!state.consume_self_started(1, "tts", 100.0));
        state.note_self_started(1, "tts", 100.0);
        // キー不一致は消費しない。
        assert!(!state.consume_self_started(1, "global", 110.0));
        // 60秒ちょうどは有効（> TTL で失効）。
        assert!(state.consume_self_started(1, "tts", 160.0));
        // 消費済みは消える。
        assert!(!state.consume_self_started(1, "tts", 160.0));
        state.note_self_started(2, "tts", 0.0);
        assert!(!state.consume_self_started(2, "tts", 61.0));
    }

    #[test]
    fn panel_texts_match_python() {
        let settings = AutoStartSettings {
            tts: true,
            global_room: Some("room1".into()),
            ..Default::default()
        };
        assert_eq!(
            status_text(&settings),
            "読み上げ: **ON**\n文字起こし: **OFF**\nミュージックパネル: **OFF**\nグローバルVC: **OFF**\nGVCルーム: room1"
        );
        assert_eq!(
            status_text(&AutoStartSettings::default())
                .lines()
                .last()
                .unwrap(),
            "GVCルーム: 未設定"
        );
        assert_eq!(toggle_label("読み上げ", true), "読み上げ: ON");
        assert_eq!(
            toggle_notice("読み上げ: ON", false),
            "読み上げの自動開始をオフにしました。"
        );
        assert!(panel_head(None).starts_with("## VC参加時の自動開始"));
        assert!(panel_head(Some("保存しました")).starts_with("保存しました\n\n## VC参加時"));
        assert_eq!(
            modal_room_values("  room  ", ""),
            (Some("room".into()), None)
        );
        assert_eq!(
            modal_room_values("   ", " pw "),
            (None, Some(" pw ".into()))
        );
        assert_eq!(feature_label("music_panel"), Some("ミュージックパネル"));
        assert_eq!(session_feature_of("music_panel"), Some("music"));
        assert_eq!(feature_label("unknown"), None);
    }
}
