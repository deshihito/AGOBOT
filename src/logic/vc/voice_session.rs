//! VC 接続の持ち主管理の純粋ロジック（状態モデルと判定・文言）。
//! 元: core/vc/voice_session.py の FEATURES / SHARED_FEATURES /
//! DEFAULT_NOTICES / feature_label / stop_hint / VoiceSessionManager の
//! can_override / can_leave / busy_message / release のリース付け替え規則
//!
//! 対象外: VoiceClient への実接続・切断、asyncio のロック/タスク管理、
//! voice_restore へのスナップショット保存、通知の実送信（文言生成まで）。
//!
//! Python 版との差分:
//! - メンバー/チャンネルは ID と管理者フラグだけの値に抽象化した。
//! - 共有リースは dict の挿入順を保つ Vec で保持する（Python の
//!   `dict.popitem()` = 最後に追加したリースへの付け替えを再現するため）。

/// core/support/emojis.py の FAILED。
pub const FAILED: &str = "<:failed:1490986584676368535>";

pub const AUTO_LEAVE_SECONDS: i64 = 180; // 誰もいない状態がこれだけ続いたら退出する（3分）
pub const DISCONNECT_GRACE_SECONDS: f64 = 5.0; // 外部切断を検知してから、自動再接続を待つ時間
pub const RECONNECT_DELAY_SECONDS: f64 = 1.0; // 切断してから入り直すまでの待ち時間

/// 機能名 → (表示名, /vc パネルの終了案内)。
pub const FEATURES: &[(&str, &str, &str)] = &[
    ("music", "音楽再生", "/vc の音楽操作パネルから停止"),
    ("record", "録音", "/vc のパネルから録音停止"),
    ("echo", "やまびこ", "/vc のパネルからやまびこ停止"),
    ("transcribe", "文字起こし", "/vc のパネルから文字起こし停止"),
    ("tts", "読み上げ", "/vc のパネルから読み上げ停止"),
    ("karaoke", "カラオケ", "/vc のパネルからカラオケ停止"),
    (
        "changer",
        "ボイスチェンジャー",
        "/vc のパネルからボイスチェンジャー停止",
    ),
    ("match", "ランダム通話", "/vc のパネルからランダム通話退出"),
    ("global", "グローバルVC", "/vc のパネルからグローバルVC退出"),
    ("radio", "ラジオ", "/vc のラジオパネルから停止"),
];

pub fn feature_label(feature: &str) -> String {
    FEATURES
        .iter()
        .find(|(key, _, _)| *key == feature)
        .map(|(_, label, _)| (*label).to_string())
        .unwrap_or_else(|| feature.to_string())
}

pub fn stop_hint(feature: &str) -> &'static str {
    FEATURES
        .iter()
        .find(|(key, _, _)| *key == feature)
        .map(|(_, _, hint)| *hint)
        .unwrap_or("/vc のパネルからVC退出")
}

/// 1つの VoiceClient を共有できる機能（voice_media が PCM/Sink を多重化する）。
pub const SHARED_FEATURES: &[&str] = &["music", "global", "transcribe", "tts", "match", "radio"];

pub fn is_shared_feature(feature: &str) -> bool {
    SHARED_FEATURES.contains(&feature)
}

/// release() の理由ごとに、使っていたチャンネルへ送るお知らせ。
/// None は送らない（コマンド側で返信する）。
pub fn default_notice(reason: &str) -> Option<&'static str> {
    match reason {
        "idle" => Some("ボイスチャンネルに誰もいない状態が{minutes}分続いたため、{label}を終了して退出しました。"),
        "disconnected" => Some("ボイスチャンネルから切断されたため、{label}を終了しました。"),
        "takeover" => Some("{by} さんが{by_label}を始めたため、{label}を終了しました。"),
        "leave" => Some("{by} さんが `/vc` で退出操作を実行したため、{label}を終了しました。"),
        _ => None,
    }
}

/// お知らせ文を組み立てる。`notice` が指定されれば理由の既定文より優先する。
/// Python の `template.format(label=..., minutes=max(1, int(auto_leave // 60)),
/// by=..., by_label=...)` と同じ置換を行う。
pub fn render_notice(
    notice: Option<&str>,
    reason: &str,
    label: &str,
    auto_leave_seconds: i64,
    by_name: Option<&str>,
    by_feature: Option<&str>,
) -> Option<String> {
    let template = notice.or_else(|| default_notice(reason))?;
    let minutes = (auto_leave_seconds / 60).max(1);
    let by_label = by_feature
        .map(feature_label)
        .unwrap_or_else(|| "別の機能".to_string());
    Some(
        template
            .replace("{minutes}", &minutes.to_string())
            .replace("{label}", label)
            .replace("{by_label}", &by_label)
            .replace("{by}", by_name.unwrap_or("だれか")),
    )
}

/// 使用中メッセージ（VoiceBusy の文面）。
/// `lease_features` は共有リースの機能名（挿入順）。
pub fn busy_message(owner_feature: &str, owner_name: &str, lease_features: &[&str]) -> String {
    let mut labels = vec![feature_label(owner_feature)];
    labels.extend(lease_features.iter().map(|f| feature_label(f)));
    format!(
        "{FAILED} いまこのサーバーのボイスチャンネルは **{}**（{owner_name} さんが開始）で使用中です。\n\
         先に `{}` で終了するか、`/vc` のパネルから退出させてから実行してください。\n\
         （開始した人・管理者が実行した場合や、開始した人が VC にいない場合はそのまま切り替わります）",
        labels.join("、"),
        stop_hint(owner_feature),
    )
}

/// 判定対象のメンバー（ID と管理者相当権限の有無だけに抽象化）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemberRef {
    pub id: i64,
    /// administrator / manage_guild / move_members のいずれかを持つ。
    pub is_admin: bool,
}

/// 別機能への切り替え（force）や停止をしてよい人か。
///
/// 開始した本人・管理者、または開始した人（リース開始者を含む）が
/// もう VC にいない場合。`channel_member_ids` は現在の VC のメンバー ID。
pub fn can_override(
    owner_id: i64,
    lease_user_ids: &[i64],
    member: Option<MemberRef>,
    channel_member_ids: &[i64],
) -> bool {
    let Some(member) = member else {
        return false;
    };
    let is_active = |id: i64| id == owner_id || lease_user_ids.contains(&id);
    if is_active(member.id) || member.is_admin {
        return true;
    }
    !channel_member_ids.iter().any(|id| is_active(*id))
}

/// `/vc` の退出操作で止めてよいか。音楽は誰でも止められる。
pub fn can_leave(
    owner_feature: &str,
    owner_id: i64,
    lease_user_ids: &[i64],
    member: Option<MemberRef>,
    channel_member_ids: &[i64],
) -> bool {
    owner_feature == "music" || can_override(owner_id, lease_user_ids, member, channel_member_ids)
}

/// 共有リース1件分。
#[derive(Debug, Clone, PartialEq)]
pub struct VoiceLease {
    pub feature: String,
    pub user_id: i64,
    pub user_name: String,
    pub started_at: f64,
}

/// セッションの状態（Discord の実物は持たない）。
#[derive(Debug, Clone, PartialEq)]
pub struct SessionState {
    pub feature: String,
    pub user_id: i64,
    pub user_name: String,
    pub channel_id: Option<i64>,
    pub started_at: f64,
    /// True の間は「誰もいない」自動退出をしない（24/7 ラジオ用）。
    pub idle_exempt: bool,
    /// 共有リース（挿入順）。
    pub shared_leases: Vec<VoiceLease>,
}

/// release(feature) の結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReleaseOutcome {
    /// その機能は持ち主でもリースでもなかった（何もしない）。
    NotPresent,
    /// 共有リースだけを解放した（接続は続く）。
    LeaseReleased,
    /// 持ち主を解放し、最後の共有リースへ付け替えた（接続は続く）。
    Promoted,
    /// セッションごと解放する（呼び出し側が切断する）。
    FullRelease,
}

impl SessionState {
    pub fn new(
        feature: &str,
        user_id: i64,
        user_name: &str,
        channel_id: Option<i64>,
        started_at: f64,
    ) -> Self {
        Self {
            feature: feature.to_string(),
            user_id,
            user_name: user_name.to_string(),
            channel_id,
            started_at,
            idle_exempt: false,
            shared_leases: Vec::new(),
        }
    }

    /// 稼働中の機能名一覧（持ち主→リースの順）。
    pub fn active_features(&self) -> Vec<&str> {
        let mut out = vec![self.feature.as_str()];
        out.extend(self.shared_leases.iter().map(|l| l.feature.as_str()));
        out
    }

    /// 共有リースを追加する。既にあれば開始者情報は元のまま（Python 版は
    /// cleanup と text_channel だけ差し替える）なので false を返す。
    pub fn add_lease(&mut self, lease: VoiceLease) -> bool {
        if self
            .shared_leases
            .iter()
            .any(|l| l.feature == lease.feature)
        {
            return false;
        }
        self.shared_leases.push(lease);
        true
    }

    /// Python の `VoiceSessionManager.release` の状態遷移だけを行う。
    /// FullRelease のときの後片付け（cleanup 実行・切断・通知）は呼び出し側。
    pub fn release(&mut self, feature: Option<&str>) -> ReleaseOutcome {
        let Some(feature) = feature else {
            return ReleaseOutcome::FullRelease;
        };
        if feature != self.feature {
            if let Some(pos) = self.shared_leases.iter().position(|l| l.feature == feature) {
                self.shared_leases.remove(pos);
                return ReleaseOutcome::LeaseReleased;
            }
            return ReleaseOutcome::NotPresent;
        }
        if !self.shared_leases.is_empty() {
            // popitem() = 最後に追加されたリースが新しい持ち主になる。
            let promoted = self.shared_leases.pop().expect("checked non-empty");
            self.feature = promoted.feature;
            self.user_id = promoted.user_id;
            self.user_name = promoted.user_name;
            self.started_at = promoted.started_at;
            return ReleaseOutcome::Promoted;
        }
        ReleaseOutcome::FullRelease
    }
}

/// 自動退出タイマーの扱い。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdleAction {
    /// タイマーを止める（免除中・人がいる・チャンネル不明）。
    Cancel,
    /// タイマーを開始する（誰もいない）。
    Start,
}

/// `_evaluate_idle` の判定。`has_humans` が None はチャンネルが取れなかった場合。
pub fn idle_action(idle_exempt: bool, has_humans: Option<bool>) -> IdleAction {
    if idle_exempt {
        return IdleAction::Cancel;
    }
    match has_humans {
        None | Some(true) => IdleAction::Cancel,
        Some(false) => IdleAction::Start,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // オラクル: Python 原本 voice_session.py を AST 抽出して実行した実測値。
    #[test]
    fn labels_and_hints() {
        assert_eq!(feature_label("music"), "音楽再生");
        assert_eq!(stop_hint("music"), "/vc の音楽操作パネルから停止");
        assert_eq!(feature_label("radio"), "ラジオ");
        assert_eq!(stop_hint("radio"), "/vc のラジオパネルから停止");
        // 未知の機能: ラベルは機能名そのまま、案内は既定文。
        assert_eq!(feature_label("unknown_x"), "unknown_x");
        assert_eq!(stop_hint("unknown_x"), "/vc のパネルからVC退出");
        assert!(is_shared_feature("match"));
        assert!(!is_shared_feature("record"));
    }

    #[test]
    fn notice_rendering() {
        // idle: minutes = max(1, 180 // 60) = 3
        assert_eq!(
            render_notice(None, "idle", "音楽再生", AUTO_LEAVE_SECONDS, None, None).as_deref(),
            Some(
                "ボイスチャンネルに誰もいない状態が3分続いたため、音楽再生を終了して退出しました。"
            ),
        );
        assert_eq!(
            render_notice(
                None,
                "takeover",
                "録音",
                AUTO_LEAVE_SECONDS,
                Some("太郎"),
                Some("music")
            )
            .as_deref(),
            Some("太郎 さんが音楽再生を始めたため、録音を終了しました。"),
        );
        // by / by_feature が無い場合の既定値。
        assert_eq!(
            render_notice(None, "leave", "ラジオ", AUTO_LEAVE_SECONDS, None, None).as_deref(),
            Some("だれか さんが `/vc` で退出操作を実行したため、ラジオを終了しました。"),
        );
        // stop / time_limit は通知なし。明示指定があればそれを使う。
        assert_eq!(
            render_notice(None, "stop", "音楽再生", AUTO_LEAVE_SECONDS, None, None),
            None
        );
        assert_eq!(
            render_notice(
                Some("📴 終了: {label}"),
                "peer_left",
                "ランダム通話",
                AUTO_LEAVE_SECONDS,
                None,
                None
            )
            .as_deref(),
            Some("📴 終了: ランダム通話"),
        );
    }

    #[test]
    fn busy_message_text() {
        let msg = busy_message("music", "太郎", &["tts"]);
        assert_eq!(
            msg,
            "<:failed:1490986584676368535> いまこのサーバーのボイスチャンネルは **音楽再生、読み上げ**（太郎 さんが開始）で使用中です。\n\
             先に `/vc の音楽操作パネルから停止` で終了するか、`/vc` のパネルから退出させてから実行してください。\n\
             （開始した人・管理者が実行した場合や、開始した人が VC にいない場合はそのまま切り替わります）"
        );
    }

    #[test]
    fn override_and_leave_rules() {
        let owner = MemberRef {
            id: 10,
            is_admin: false,
        };
        let other = MemberRef {
            id: 99,
            is_admin: false,
        };
        let admin = MemberRef {
            id: 98,
            is_admin: true,
        };
        // 本人・管理者は常に可。
        assert!(can_override(10, &[], Some(owner), &[10]));
        assert!(can_override(10, &[], Some(admin), &[10]));
        // リース開始者も本人扱い。
        assert!(can_override(
            10,
            &[20],
            Some(MemberRef {
                id: 20,
                is_admin: false
            }),
            &[10, 20]
        ));
        // 開始者が VC にいる間は他人は不可。
        assert!(!can_override(10, &[], Some(other), &[10, 99]));
        // 開始者が VC にいなければ他人でも可。
        assert!(can_override(10, &[], Some(other), &[99]));
        // member が無い場合は不可。
        assert!(!can_override(10, &[], None, &[]));
        // 音楽は誰でも退出できる。それ以外は can_override と同じ。
        assert!(can_leave("music", 10, &[], Some(other), &[10, 99]));
        assert!(!can_leave("record", 10, &[], Some(other), &[10, 99]));
    }

    #[test]
    fn release_transitions() {
        let mut s = SessionState::new("music", 10, "太郎", Some(1), 100.0);
        assert!(s.add_lease(VoiceLease {
            feature: "tts".into(),
            user_id: 20,
            user_name: "花子".into(),
            started_at: 110.0,
        }));
        assert!(s.add_lease(VoiceLease {
            feature: "radio".into(),
            user_id: 30,
            user_name: "次郎".into(),
            started_at: 120.0,
        }));
        // 同じ機能のリースは二重に入らない。
        assert!(!s.add_lease(VoiceLease {
            feature: "tts".into(),
            user_id: 21,
            user_name: "別人".into(),
            started_at: 130.0,
        }));
        assert_eq!(s.active_features(), ["music", "tts", "radio"]);
        // リースだけの解放。
        assert_eq!(s.release(Some("tts")), ReleaseOutcome::LeaseReleased);
        assert_eq!(s.active_features(), ["music", "radio"]);
        // 無い機能は NotPresent。
        assert_eq!(s.release(Some("karaoke")), ReleaseOutcome::NotPresent);
        // 持ち主の解放 → 最後のリース (radio) へ付け替え。
        assert_eq!(s.release(Some("music")), ReleaseOutcome::Promoted);
        assert_eq!(s.feature, "radio");
        assert_eq!(s.user_id, 30);
        assert_eq!(s.started_at, 120.0);
        // リースが無くなれば全解放。
        assert_eq!(s.release(Some("radio")), ReleaseOutcome::FullRelease);
        assert_eq!(s.release(None), ReleaseOutcome::FullRelease);
    }

    #[test]
    fn idle_decision() {
        assert_eq!(idle_action(true, Some(false)), IdleAction::Cancel);
        assert_eq!(idle_action(false, None), IdleAction::Cancel);
        assert_eq!(idle_action(false, Some(true)), IdleAction::Cancel);
        assert_eq!(idle_action(false, Some(false)), IdleAction::Start);
    }
}
