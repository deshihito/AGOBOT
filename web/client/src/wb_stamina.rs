//! スタミナとダッシュ/泳ぎ入力判定（純粋ロジック）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/stamina.ts。
//! ダッシュと泳ぎで減り、使わなければ自動で戻る。空になるとダッシュは
//! 一定量回復するまで封じられ、水中で空になると陸へ戻される。

/// スタミナ上限。
pub const STAMINA_MAX: f64 = 100.0;
/// ダッシュ（陸）の消費（/秒）。
pub const DASH_DRAIN_PER_SEC: f64 = 22.0;
/// 泳ぎの消費（/秒）。
pub const SWIM_DRAIN_PER_SEC: f64 = 7.0;
/// ダッシュ泳ぎの消費（/秒）。
pub const SWIM_DASH_DRAIN_PER_SEC: f64 = 26.0;
/// 回復量（/秒）。
pub const STAMINA_REGEN_PER_SEC: f64 = 16.0;
/// 使い終わってから回復が始まるまでの遅延（秒）。
pub const STAMINA_REGEN_DELAY_SEC: f64 = 0.8;
/// 空になった後、ダッシュが再び使えるようになる回復量。
pub const DASH_RELOCK_STAMINA: f64 = 30.0;
/// 水中で空になった際、陸へ戻された直後に置かれる下限値。
pub const SWIM_RESCUE_STAMINA: f64 = 20.0;
/// 満タンでもゲージを出し続ける「最近使った」時間（秒）。
pub const STAMINA_GAUGE_HOLD_SEC: f64 = 1.6;
/// スティックをダッシュとみなす倒し量（0〜1、この値を超えたら）。
pub const STICK_DASH_THRESHOLD: f64 = 0.85;
/// キー2度押しとみなす間隔（ミリ秒）。
pub const DOUBLE_TAP_MS: f64 = 300.0;

/// スタミナの使い道。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaminaUse {
    None,
    Dash,
    Swim,
    SwimDash,
}

/// スタミナの状態。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StaminaState {
    /// 現在量（0〜STAMINA_MAX）。
    pub value: f64,
    /// 空になった（ダッシュ封じ中）。
    pub exhausted: bool,
    /// 最後に消費してからの経過（秒）。
    pub idle_sec: f64,
}

/// 初期状態（満タン）。
pub fn create_stamina() -> StaminaState {
    StaminaState {
        value: STAMINA_MAX,
        exhausted: false,
        idle_sec: STAMINA_GAUGE_HOLD_SEC,
    }
}

/// 使い道ごとの消費レート（/秒）。
pub fn stamina_drain_rate(use_: StaminaUse) -> f64 {
    match use_ {
        StaminaUse::Dash => DASH_DRAIN_PER_SEC,
        StaminaUse::Swim => SWIM_DRAIN_PER_SEC,
        StaminaUse::SwimDash => SWIM_DASH_DRAIN_PER_SEC,
        StaminaUse::None => 0.0,
    }
}

/// ダッシュできるか（残量があり、空封じ中でない）。
pub fn can_dash(s: &StaminaState) -> bool {
    s.value > 0.0 && !s.exhausted
}

/// stepStamina の結果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StaminaStep {
    pub state: StaminaState,
    /// この step で空になった瞬間か。
    pub emptied: bool,
}

/// dt 秒ぶん進める。消費中は減らし、空になった瞬間に emptied=true。
/// 使っていない間は遅延の後に回復し、満タンで止まる。
pub fn step_stamina(s: &StaminaState, use_: StaminaUse, dt: f64) -> StaminaStep {
    let step = dt.max(0.0);
    let rate = stamina_drain_rate(use_);
    if rate > 0.0 {
        let value = (s.value - rate * step).max(0.0);
        let emptied = value <= 0.0 && s.value > 0.0;
        return StaminaStep {
            state: StaminaState {
                value,
                exhausted: s.exhausted || emptied,
                idle_sec: 0.0,
            },
            emptied,
        };
    }
    let idle_before = s.idle_sec;
    let idle_sec = idle_before + step;
    let regen_time = (idle_sec - STAMINA_REGEN_DELAY_SEC).max(0.0)
        - (idle_before - STAMINA_REGEN_DELAY_SEC).max(0.0);
    let value = (s.value + STAMINA_REGEN_PER_SEC * regen_time).min(STAMINA_MAX);
    StaminaStep {
        state: StaminaState {
            value,
            exhausted: s.exhausted && value < DASH_RELOCK_STAMINA,
            idle_sec,
        },
        emptied: false,
    }
}

/// 水中で空になった際の帰還後スタミナ（下限値を置き、ダッシュ封じは継続）。
pub fn rescue_stamina(s: &StaminaState) -> StaminaState {
    StaminaState {
        value: s.value.max(SWIM_RESCUE_STAMINA),
        exhausted: true,
        idle_sec: 0.0,
    }
}

/// 円形ゲージを出すか（満タンかつ十分に放置されていたら隠す）。
pub fn stamina_gauge_visible(s: &StaminaState) -> bool {
    s.value < STAMINA_MAX || s.idle_sec < STAMINA_GAUGE_HOLD_SEC
}

/// スティックの倒し量がダッシュ域か。
pub fn is_stick_dash(dx: f64, dy: f64) -> bool {
    dx.hypot(dy) > STICK_DASH_THRESHOLD
}

// ---- キー2度押し（ダッシュ） ----

/// 2度押し判定の記録。
#[derive(Debug, Clone, PartialEq)]
pub struct TapTracker {
    /// 最後に押されたキー（移動キー以外は None に倒す）。
    pub key: Option<String>,
    /// 最後に押された時刻（ミリ秒）。
    pub at: f64,
}

/// 初期状態の TapTracker。
pub fn create_tap_tracker() -> TapTracker {
    TapTracker { key: None, at: 0.0 }
}

/// キーを押したことを記録し、同じキーが DOUBLE_TAP_MS 以内に再び
/// 押されていたら double_tapped=true を返す。
pub fn register_key_tap(t: &TapTracker, key: &str, now_ms: f64) -> (TapTracker, bool) {
    let double_tapped =
        t.key.as_deref() == Some(key) && now_ms >= t.at && now_ms - t.at <= DOUBLE_TAP_MS;
    (
        TapTracker {
            key: Some(key.to_string()),
            at: now_ms,
        },
        double_tapped,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 原本 TS（stamina.ts）を Node で実行したオラクル値。
    #[test]
    fn stamina_matches_oracle() {
        let mut s = create_stamina();
        for _ in 0..10 {
            s = step_stamina(&s, StaminaUse::Dash, 0.5).state;
        }
        assert_eq!(s.value, 0.0);
        assert!(s.exhausted);
        assert_eq!(s.idle_sec, 0.0);
        for _ in 0..20 {
            s = step_stamina(&s, StaminaUse::None, 0.5).state;
        }
        assert_eq!(s.value, 100.0);
        assert!(!s.exhausted);
        assert!((s.idle_sec - 10.0).abs() < 1e-9);

        let s2 = create_stamina();
        let r = step_stamina(&s2, StaminaUse::Swim, 20.0);
        assert_eq!(r.state.value, 0.0);
        assert!(r.emptied);
        assert!(r.state.exhausted);
        let rescued = rescue_stamina(&r.state);
        assert_eq!(rescued.value, 20.0);
        assert!(rescued.exhausted);
        assert_eq!(rescued.idle_sec, 0.0);
    }

    #[test]
    fn double_tap_window() {
        let t = create_tap_tracker();
        let (t, d) = register_key_tap(&t, "KeyW", 1000.0);
        assert!(!d);
        let (t, d) = register_key_tap(&t, "KeyW", 1250.0);
        assert!(d);
        let (_, d) = register_key_tap(&t, "KeyW", 1600.0);
        assert!(!d);
        let (_, d) = register_key_tap(&t, "KeyA", 1300.0);
        assert!(!d);
    }

    #[test]
    fn gauge_visibility() {
        let s = create_stamina();
        assert!(!stamina_gauge_visible(&s));
        let s = step_stamina(&s, StaminaUse::Dash, 0.1).state;
        assert!(stamina_gauge_visible(&s));
    }
}
