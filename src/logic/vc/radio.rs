//! 24/7 ラジオの局表・設定正規化・再接続バックオフの純粋ロジック。
//! 元: core/vc/radio.py の Station / STATIONS / clean_radio_settings /
//! RadioState のバックオフ進行 / session_has_radio /
//! _supervise_guild の復帰判定
//!
//! 対象外: FFmpeg ストリームの再生、VoiceSession への acquire/release、
//! guild_settings への保存、スーパーバイザーの周期実行そのもの。
//!
//! Python 版との差分:
//! - 設定は最小 Json 型で受ける（保存形式の解釈だけを移植）。
//! - スーパーバイザーの分岐は SuperviseAction の判定として切り出した。

/// 最小限の JSON 値（保存済み設定の解釈用）。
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

    /// Python の真値判定（bool(...)）。
    pub fn truthy(&self) -> bool {
        match self {
            Json::Null => false,
            Json::Bool(b) => *b,
            Json::Int(n) => *n != 0,
            Json::Num(n) => *n != 0.0,
            Json::Str(s) => !s.is_empty(),
            Json::Arr(items) => !items.is_empty(),
            Json::Obj(pairs) => !pairs.is_empty(),
        }
    }
}

pub const FEATURE: &str = "radio";
pub const SOURCE_KEY: &str = "radio";
pub const SECTION: &str = "radio";

// ストリームが落ちたときの再接続間隔（秒）。
pub const RESTART_BACKOFF_START: f64 = 5.0;
pub const RESTART_BACKOFF_MAX: f64 = 60.0;
pub const FFMPEG_BEFORE_OPTIONS: &str = "-reconnect 1 -reconnect_streamed 1 -reconnect_delay_max 5";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Station {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub url: &'static str,
}

/// 公式ストリーム（外部プレイヤーでの再生を公式が案内している局のみ）。
pub const STATIONS: &[Station] = &[
    Station {
        id: "groovesalad",
        name: "SomaFM Groove Salad",
        desc: "アンビエント",
        url: "https://ice1.somafm.com/groovesalad-128-mp3",
    },
    Station {
        id: "lush",
        name: "SomaFM Lush",
        desc: "チルアウト",
        url: "https://ice1.somafm.com/lush-128-mp3",
    },
    Station {
        id: "dronezone",
        name: "SomaFM Drone Zone",
        desc: "ドローン／作業用",
        url: "https://ice1.somafm.com/dronezone-128-mp3",
    },
    Station {
        id: "poptron",
        name: "SomaFM PopTron",
        desc: "エレクトロポップ",
        url: "https://ice1.somafm.com/poptron-128-mp3",
    },
    Station {
        id: "secretagent",
        name: "SomaFM Secret Agent",
        desc: "ラウンジ／スパイジャズ",
        url: "https://ice1.somafm.com/secretagent-128-mp3",
    },
    Station {
        id: "nightride",
        name: "Nightride FM",
        desc: "シンセウェーブ",
        url: "https://stream.nightride.fm/nightride.mp3",
    },
];

pub const DEFAULT_STATION: &str = "groovesalad";

pub fn station_by_id(id: &str) -> Option<&'static Station> {
    STATIONS.iter().find(|s| s.id == id)
}

/// 正規化済みのラジオ設定。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadioSettings {
    pub station: String,
    pub channel_id: Option<i64>,
    pub always_on: bool,
    pub playing: bool,
}

impl Default for RadioSettings {
    fn default() -> Self {
        Self {
            station: DEFAULT_STATION.to_string(),
            channel_id: None,
            always_on: false,
            playing: false,
        }
    }
}

/// 保存済みラジオ設定を検証して正規化する（壊れた値は既定に落とす）。
pub fn clean_radio_settings(raw: &Json) -> RadioSettings {
    let mut out = RadioSettings::default();
    if !matches!(raw, Json::Obj(_)) {
        return out;
    }
    if let Some(Json::Str(station)) = raw.get("station") {
        if station_by_id(station).is_some() {
            out.station = station.clone();
        }
    }
    // Python: isinstance(channel_id, int) and not bool and > 0。
    // float は int ではないので対象外。
    if let Some(Json::Int(channel_id)) = raw.get("channel_id") {
        if *channel_id > 0 {
            out.channel_id = Some(*channel_id);
        }
    }
    out.always_on = raw.get("always_on").map(Json::truthy).unwrap_or(false);
    out.playing = raw.get("playing").map(Json::truthy).unwrap_or(false);
    out
}

/// ラジオのランタイム状態（再接続バックオフの進行）。
#[derive(Debug, Clone, PartialEq)]
pub struct RadioState {
    pub station_id: String,
    pub channel_id: Option<i64>,
    /// 流し続けたい状態か（手動停止で false）。
    pub desired: bool,
    pub backoff: f64,
}

impl Default for RadioState {
    fn default() -> Self {
        Self {
            station_id: DEFAULT_STATION.to_string(),
            channel_id: None,
            desired: false,
            backoff: RESTART_BACKOFF_START,
        }
    }
}

impl RadioState {
    /// 再生を開始した（_play）: バックオフを初期値へ戻す。
    pub fn note_play_started(&mut self) {
        self.backoff = RESTART_BACKOFF_START;
    }

    /// 再接続ジョブの待ち時間を取り、次回分を倍増させる（上限あり）。
    /// Python の _restart_job: sleep(backoff) のあと backoff = min(MAX, backoff * 2)。
    pub fn restart_delay_and_advance(&mut self) -> f64 {
        let delay = self.backoff;
        self.backoff = (self.backoff * 2.0).min(RESTART_BACKOFF_MAX);
        delay
    }
}

/// セッションがラジオを持っているか（持ち主か共有リースか）。
pub fn session_has_radio(owner_feature: &str, lease_features: &[&str]) -> bool {
    owner_feature == FEATURE || lease_features.contains(&FEATURE)
}

/// スーパーバイザー（_supervise_guild）の 1 サーバー分の判定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuperviseAction {
    /// 何もしない。
    Skip,
    /// セッションはあるが音源が無いので同じ接続で流し直す。
    ReplayInPlace,
    /// セッションから作り直す（start_radio を呼ぶ）。
    RestartStream,
}

#[allow(clippy::too_many_arguments)]
pub fn supervise_action(
    cfg: &RadioSettings,
    guild_found: bool,
    channel_found: bool,
    has_radio_session: bool,
    vc_connected: bool,
    has_source: bool,
) -> SuperviseAction {
    if !(cfg.always_on && cfg.playing) {
        return SuperviseAction::Skip;
    }
    if !guild_found || cfg.channel_id.is_none() {
        return SuperviseAction::Skip;
    }
    if has_radio_session && vc_connected {
        return if has_source {
            SuperviseAction::Skip
        } else {
            SuperviseAction::ReplayInPlace
        };
    }
    if !channel_found {
        return SuperviseAction::Skip;
    }
    SuperviseAction::RestartStream
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(pairs: Vec<(&str, Json)>) -> Json {
        Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    #[test]
    fn stations_table() {
        assert_eq!(STATIONS.len(), 6);
        assert_eq!(station_by_id("lush").map(|s| s.name), Some("SomaFM Lush"));
        assert_eq!(
            station_by_id("nightride").map(|s| s.url),
            Some("https://stream.nightride.fm/nightride.mp3")
        );
        assert_eq!(station_by_id("bad"), None);
        assert_eq!(
            station_by_id(DEFAULT_STATION).map(|s| s.desc),
            Some("アンビエント")
        );
    }

    // オラクル: Python 原本 clean_radio_settings を実行した実測値。
    #[test]
    fn clean_settings_matches_python() {
        let default = RadioSettings::default();
        assert_eq!(clean_radio_settings(&Json::Null), default);
        assert_eq!(clean_radio_settings(&obj(vec![])), default);
        assert_eq!(
            clean_radio_settings(&obj(vec![("station", Json::Str("lush".into()))])).station,
            "lush"
        );
        // 未知の局・文字列でない局は既定へ落ちる。
        assert_eq!(
            clean_radio_settings(&obj(vec![("station", Json::Str("bad".into()))])).station,
            "groovesalad"
        );
        assert_eq!(
            clean_radio_settings(&obj(vec![("station", Json::Int(5))])).station,
            "groovesalad"
        );
        // channel_id: 正の int だけ通る（bool・0・負・文字列・float は None）。
        assert_eq!(
            clean_radio_settings(&obj(vec![("channel_id", Json::Int(123))])).channel_id,
            Some(123)
        );
        for bad in [
            Json::Bool(true),
            Json::Int(0),
            Json::Int(-3),
            Json::Str("99".into()),
            Json::Num(42.0),
        ] {
            assert_eq!(
                clean_radio_settings(&obj(vec![("channel_id", bad)])).channel_id,
                None
            );
        }
        // 真値判定は Python の bool() と同じ。
        let cleaned = clean_radio_settings(&obj(vec![
            ("always_on", Json::Int(1)),
            ("playing", Json::Str("x".into())),
        ]));
        assert!(cleaned.always_on && cleaned.playing);
        let cleaned = clean_radio_settings(&obj(vec![
            ("station", Json::Str("nightride".into())),
            ("channel_id", Json::Int(42)),
            ("always_on", Json::Bool(true)),
            ("playing", Json::Bool(true)),
        ]));
        assert_eq!(
            cleaned,
            RadioSettings {
                station: "nightride".into(),
                channel_id: Some(42),
                always_on: true,
                playing: true,
            }
        );
    }

    #[test]
    fn backoff_progression() {
        let mut state = RadioState::default();
        let delays: Vec<f64> = (0..6).map(|_| state.restart_delay_and_advance()).collect();
        assert_eq!(delays, [5.0, 10.0, 20.0, 40.0, 60.0, 60.0]);
        state.note_play_started();
        assert_eq!(state.backoff, RESTART_BACKOFF_START);
    }

    #[test]
    fn supervise_decisions() {
        let on = RadioSettings {
            station: "lush".into(),
            channel_id: Some(42),
            always_on: true,
            playing: true,
        };
        // 24/7 でない・再生中でないなら何もしない。
        assert_eq!(
            supervise_action(&RadioSettings::default(), true, true, false, false, false),
            SuperviseAction::Skip
        );
        // チャンネル未設定なら何もしない。
        let no_channel = RadioSettings {
            channel_id: None,
            ..on.clone()
        };
        assert_eq!(
            supervise_action(&no_channel, true, true, false, false, false),
            SuperviseAction::Skip
        );
        // セッションあり・接続あり・音源なし → 流し直し。
        assert_eq!(
            supervise_action(&on, true, true, true, true, false),
            SuperviseAction::ReplayInPlace
        );
        // 音源まであるなら何もしない。
        assert_eq!(
            supervise_action(&on, true, true, true, true, true),
            SuperviseAction::Skip
        );
        // セッションが無くチャンネルがある → 作り直し。
        assert_eq!(
            supervise_action(&on, true, true, false, false, false),
            SuperviseAction::RestartStream
        );
        // チャンネルが消えていたら何もしない。
        assert_eq!(
            supervise_action(&on, true, false, false, false, false),
            SuperviseAction::Skip
        );
        assert!(session_has_radio("radio", &[]));
        assert!(session_has_radio("music", &["radio"]));
        assert!(!session_has_radio("music", &["tts"]));
    }
}
