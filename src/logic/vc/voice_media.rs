//! 共有 VoiceClient のメディア経路の純粋ロジック（PCM ミックス）。
//! 元: core/vc/voice_media.py の FRAME_BYTES / _mix_frames と、
//! SharedAudioSource.read のタップ分岐の選択規則
//!
//! 対象外: SharedAudioSource / SharedReceiveSink の実体（discord の
//! AudioSource / voice_recv の Sink としての配線）、VoiceClient への
//! play/listen の接続。
//!
//! Python 版との差分:
//! - サンプルは i16 リトルエンディアンとして読み書きする（array('h') の
//!   ネイティブエンディアンは実行環境が LE 前提）。

/// 20 ms, 48 kHz, stereo, signed 16-bit PCM のバイト数。
pub const FRAME_BYTES: usize = 3840;

/// 無音フレーム。
pub fn silence_frame() -> Vec<u8> {
    vec![0; FRAME_BYTES]
}

fn pad_or_truncate(frame: &[u8]) -> Vec<u8> {
    let mut out = frame[..frame.len().min(FRAME_BYTES)].to_vec();
    out.resize(FRAME_BYTES, 0);
    out
}

/// 複数ソースのフレームを 1 フレームへミックスする。
///
/// Python の `_mix_frames`: 空フレームは捨て、各フレームを FRAME_BYTES へ
/// 切り詰め/ゼロ埋めする。1 本だけならそのまま。同時ソース数に応じて
/// ゲイン `n ** -0.5` を掛け、`int()`（0 方向切り捨て）してから
/// i16 範囲へハードリミットする。
pub fn mix_frames(frames: &[&[u8]]) -> Vec<u8> {
    let frames: Vec<Vec<u8>> = frames
        .iter()
        .filter(|f| !f.is_empty())
        .map(|f| pad_or_truncate(f))
        .collect();
    if frames.is_empty() {
        return silence_frame();
    }
    if frames.len() == 1 {
        return frames.into_iter().next().expect("checked non-empty");
    }
    let samples = FRAME_BYTES / 2;
    let mut accum = vec![0i32; samples];
    for frame in &frames {
        for (i, chunk) in frame.as_chunks::<2>().0.iter().enumerate() {
            accum[i] += i16::from_le_bytes(*chunk) as i32;
        }
    }
    let gain = (frames.len() as f64).powf(-0.5);
    let mut out = Vec::with_capacity(FRAME_BYTES);
    for sum in accum {
        // Python の int(sample * gain) は 0 方向への切り捨て。
        let scaled = (sum as f64 * gain) as i64;
        let value = scaled.clamp(-32768, 32767) as i16;
        out.extend_from_slice(&value.to_le_bytes());
    }
    out
}

/// タップ（再生ミックスの分岐）へ渡すフレームを選ぶ。
///
/// Python の SharedAudioSource.read: `exclude_key` のソースは分岐側の
/// ミックスから除く（相手の音を相手へ送り返すループ防止）。
/// 対象が無ければ None（コールバックを呼ばない）。
pub fn tap_mix(keyed_frames: &[(&str, &[u8])], exclude_key: Option<&str>) -> Option<Vec<u8>> {
    let selected: Vec<&[u8]> = keyed_frames
        .iter()
        .filter(|(key, _)| Some(*key) != exclude_key)
        .map(|(_, frame)| *frame)
        .collect();
    if selected.is_empty() {
        return None;
    }
    Some(mix_frames(&selected))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame_of(value: i16) -> Vec<u8> {
        let mut out = Vec::with_capacity(FRAME_BYTES);
        for _ in 0..(FRAME_BYTES / 2) {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out
    }

    fn first_sample(frame: &[u8]) -> i16 {
        i16::from_le_bytes([frame[0], frame[1]])
    }

    // オラクル: Python 原本 _mix_frames を実行した実測値。
    #[test]
    fn mix_matches_python() {
        // 空 → 無音フレーム。
        let silence = mix_frames(&[]);
        assert_eq!(silence.len(), FRAME_BYTES);
        assert!(silence.iter().all(|b| *b == 0));
        // 空フレームだけでも無音。
        assert_eq!(mix_frames(&[b"".as_slice()]), silence);
        // 1 本はそのまま。
        let one = frame_of(100);
        assert_eq!(mix_frames(&[&one]), one);
        // 2 本の 1000 → int(2000 * 2**-0.5) = 1414。
        let a = frame_of(1000);
        assert_eq!(first_sample(&mix_frames(&[&a, &a])), 1414);
        // 短いフレームはゼロ埋めされる。
        let mixed = mix_frames(&[&[1u8, 0u8]]);
        assert_eq!(mixed.len(), FRAME_BYTES);
        assert_eq!(first_sample(&mixed), 1);
        assert_eq!(i16::from_le_bytes([mixed[2], mixed[3]]), 0);
        // ハードリミット（正負とも）。
        let loud = frame_of(30000);
        assert_eq!(first_sample(&mix_frames(&[&loud, &loud])), 32767);
        let neg = frame_of(-30000);
        assert_eq!(first_sample(&mix_frames(&[&neg, &neg])), -32768);
    }

    #[test]
    fn tap_excludes_key() {
        let a = frame_of(100);
        let b = frame_of(200);
        let keyed: Vec<(&str, &[u8])> = vec![("match", &a), ("music", &b)];
        // 除外すると残り 1 本がそのまま返る。
        assert_eq!(tap_mix(&keyed, Some("match")), Some(b.clone()));
        // 全部除外されると何も渡さない。
        let only: Vec<(&str, &[u8])> = vec![("match", &a)];
        assert_eq!(tap_mix(&only, Some("match")), None);
        // 除外なしなら両方ミックス。
        assert!(tap_mix(&keyed, None).is_some());
    }
}
