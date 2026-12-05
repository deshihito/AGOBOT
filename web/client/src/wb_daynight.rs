//! 昼夜サイクルと歩行アニメーション曲線、季節・天気（純粋ロジック）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/daynight.ts + anim.ts +
//! seasons.ts + weather.ts。位相は unix 時刻から一意に決まる共有時計。

/// 1 日の長さ（秒）。
pub const DAY_CYCLE_SEC: f64 = 240.0;

/// 現在の昼夜位相（0=真夜中、0.5=真昼）。
pub fn phase_at_time(unix_sec: f64) -> f64 {
    let t = (unix_sec / DAY_CYCLE_SEC) % 1.0;
    if t < 0.0 {
        t + 1.0
    } else {
        t
    }
}

/// 夜の暗さ（0=昼、1=真夜中）。
pub fn night_amount(t: f64) -> f64 {
    if t < 0.18 || t > 0.9 {
        return 1.0;
    }
    if t > 0.24 && t < 0.8 {
        return 0.0;
    }
    if t <= 0.24 {
        return 1.0 - (t - 0.18) / 0.06;
    }
    (t - 0.8) / 0.1
}

/// ゲームプレイ上の「夜」か（原本 daynight.ts の公開 API。コアでは
/// night_amount を直接使うため、判定はこちらに揃えて残す）。
#[allow(dead_code)]
pub fn is_night_phase(t: f64) -> bool {
    night_amount(t) > 0.5
}

// ---------------------------------------------------------------- アニメーション

/// 指数減衰で target へ寄せる（カメラ追従）。
pub fn damp(current: f64, target: f64, rate: f64, dt: f64) -> f64 {
    if dt <= 0.0 {
        return current;
    }
    target + (current - target) * (-rate * dt).exp()
}

/// 歩行位相の進み（ラジアン/タイル）。
pub const WALK_PHASE_PER_TILE: f64 = 2.6;

/// 歩行位相を進める。
pub fn advance_walk_phase(phase: f64, speed: f64, dt: f64) -> f64 {
    phase + speed.abs() * WALK_PHASE_PER_TILE * dt.max(0.0)
}

/// 歩行の上下動（0〜1）。
pub fn walk_bob(phase: f64) -> f64 {
    phase.sin().abs()
}

/// 歩行の潰れ（scaleY、1 が等倍）。
pub fn walk_squash_y(phase: f64) -> f64 {
    1.0 - 0.055 * phase.sin().abs()
}

/// 移動方向への体の傾き（ラジアン、最大 ±0.09）。
pub fn move_lean(speed_ratio: f64) -> f64 {
    speed_ratio.clamp(-1.0, 1.0) * 0.09
}

// ---------------------------------------------------------------- 季節

/// 季節の長さ（ミリ秒、7日）。
pub const SEASON_LENGTH_MS: f64 = 7.0 * 24.0 * 3600.0 * 1000.0;

/// 季節インデックス（0=春）。
pub fn season_index_of(now_ms: f64) -> i64 {
    (now_ms / SEASON_LENGTH_MS).floor() as i64
}

/// 現在の季節 ID。
pub fn season_of(now_ms: f64) -> &'static str {
    match season_index_of(now_ms).rem_euclid(4) {
        0 => "spring",
        1 => "summer",
        2 => "autumn",
        _ => "winter",
    }
}

/// 季節の表示名。
pub fn season_name(id: &str) -> &'static str {
    match id {
        "spring" => "春",
        "summer" => "夏",
        "autumn" => "秋",
        _ => "冬",
    }
}

/// 季節の残り日数（当日は 0）。
pub fn season_days_left(now_ms: f64) -> i64 {
    let elapsed = now_ms.rem_euclid(SEASON_LENGTH_MS);
    ((SEASON_LENGTH_MS - elapsed) / 86_400_000.0).ceil() as i64 - 1
}

// ---------------------------------------------------------------- 天気

/// 天気の周期（秒）。
pub const WEATHER_PERIOD_SEC: f64 = 360.0;

/// その時刻の天気（"clear" | "rain"）。weather.ts の決定的ハッシュと一致。
pub fn weather_at(unix_sec: f64) -> &'static str {
    let idx = (unix_sec / WEATHER_PERIOD_SEC).floor() as i64;
    let mut h = idx as i32;
    h = (h ^ (((h as u32) >> 15) as i32)).wrapping_mul(2_246_822_519_u32 as i32);
    h ^= ((h as u32) >> 13) as i32;
    h = h.wrapping_mul(3_266_489_917_u32 as i32);
    h ^= ((h as u32) >> 16) as i32;
    if ((h as u32) as f64) / 4_294_967_296.0 < 0.35 {
        "rain"
    } else {
        "clear"
    }
}

/// 天気の表示名。
pub fn weather_name(kind: &str) -> &'static str {
    if kind == "rain" {
        "雨"
    } else {
        "晴れ"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 原本 TS（daynight.ts / seasons.ts / weather.ts）を Node で実行した
    /// オラクル値。weather のハッシュ式は weather.ts の実装に合わせる。
    #[test]
    fn phase_and_night_match_oracle() {
        let cases: &[(f64, f64, f64)] = &[
            (0.0, 0.0, 1.0),
            (1_000_000_000.0, 0.666667, 0.0),
            (1_700_000_000.0, 0.333333, 0.0),
            (1_765_000_000.0, 0.666667, 0.0),
        ];
        for &(t, phase, night) in cases {
            let p = phase_at_time(t);
            assert!((p - phase).abs() < 1e-5, "phase({t}) = {p}");
            assert!((night_amount(p) - night).abs() < 1e-5, "night({t})");
        }
        assert!(is_night_phase(0.0));
        assert!(!is_night_phase(0.5));
    }

    #[test]
    fn weather_matches_oracle() {
        let cases: &[(f64, &str)] = &[
            (0.0, "rain"),
            (3600.0, "clear"),
            (86400.0, "clear"),
            (1_700_000_000.0, "clear"),
            (1_765_000_000.0, "clear"),
        ];
        for &(t, want) in cases {
            assert_eq!(weather_at(t), want, "weatherAt({t})");
        }
    }

    #[test]
    fn season_matches_oracle() {
        let cases: &[(f64, &str, i64)] = &[
            (0.0, "spring", 6),
            (2_592_000_000.0, "spring", 4),
            (8_640_000_000.0, "autumn", 4),
            (17_280_000_000.0, "spring", 2),
            (25_920_000_000.0, "autumn", 0),
            (1_700_000_000_000.0, "autumn", 1),
        ];
        for &(t, id, left) in cases {
            assert_eq!(season_of(t), id, "seasonOf({t})");
            assert_eq!(season_days_left(t), left, "seasonDaysLeft({t})");
        }
    }
}
