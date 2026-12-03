//! voice_recv の DAVE 対応パッチのうち、MediaType 候補の列挙モデル。
//!
//! 元: `core/vc/voice_recv_patch.py`。
//!
//! 対象外: モンキーパッチそのもの（VoiceRecvClient へのメソッド追加）と
//! DAVE 復号。ここでは候補列挙の意味論（クラス収集の順序、属性の優先順、
//! (型, repr) での重複排除）だけを、クラスを模した入力で移植する。

/// DAVE でも暗号化されずに送られてくる Opus の無音フレーム。
pub const DAVE_SILENCE_FRAME: [u8; 3] = [0xf8, 0xff, 0xfe];

/// MediaType の値（重複排除キーは (型名, repr)）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MediaValue {
    pub type_name: String,
    pub repr: String,
}

/// MediaType クラスの模像。属性が無い場合は None、
/// `cls(0)` が例外になる場合は zero を None にする。
#[derive(Debug, Clone)]
pub struct MediaTypeClass {
    /// クラス名（同一性の判定に使う）。
    pub name: String,
    pub audio: Option<MediaValue>,
    pub audio_alt: Option<MediaValue>,
    pub audio_upper: Option<MediaValue>,
    /// `cls(0)` の結果。
    pub zero: Option<MediaValue>,
}

/// クラス収集（_media_type_classes）の順序モデル。
/// davey 本体 → セッションのモジュール → 名前に "dave" を含む
/// モジュール群、という優先順で集めたクラス列を、同一クラスを
/// 除いて返す。入力はその順序で並んだ候補クラス列。
pub fn collect_media_type_classes(candidates: &[MediaTypeClass]) -> Vec<MediaTypeClass> {
    let mut found: Vec<MediaTypeClass> = Vec::new();
    for cls in candidates {
        if !found.iter().any(|f| f.name == cls.name) {
            found.push(cls.clone());
        }
    }
    found
}

/// MediaType 候補の列挙（_media_type_candidates）。
/// 各クラスについて audio / Audio / AUDIO 属性 → `cls(0)` の順に集め、
/// (型, repr) で重複を除き、最後に整数 0 を足す。
pub fn media_type_candidates(classes: &[MediaTypeClass]) -> Vec<MediaValue> {
    let mut candidates: Vec<MediaValue> = Vec::new();
    let add = |value: &MediaValue, list: &mut Vec<MediaValue>| {
        if !list.contains(value) {
            list.push(value.clone());
        }
    };
    for cls in classes {
        for value in [&cls.audio, &cls.audio_alt, &cls.audio_upper, &cls.zero]
            .into_iter()
            .flatten()
        {
            add(value, &mut candidates);
        }
    }
    add(
        &MediaValue {
            type_name: "int".to_string(),
            repr: "0".to_string(),
        },
        &mut candidates,
    );
    candidates
}

#[cfg(test)]
mod tests {
    use super::*;

    fn val(t: &str, r: &str) -> MediaValue {
        MediaValue {
            type_name: t.to_string(),
            repr: r.to_string(),
        }
    }

    #[test]
    fn candidates_order_and_dedup() {
        assert_eq!(DAVE_SILENCE_FRAME, [0xf8, 0xff, 0xfe]);
        let class_a = MediaTypeClass {
            name: "MediaType".to_string(),
            audio: Some(val("MediaType", "MediaType.audio")),
            audio_alt: None,
            audio_upper: Some(val("MediaType", "MediaType.audio")), // repr が同じ → 重複排除
            zero: Some(val("MediaType", "MediaType(0)")),
        };
        let class_b = MediaTypeClass {
            name: "OtherMediaType".to_string(),
            audio: None,
            audio_alt: None,
            audio_upper: None,
            zero: None, // cls(0) が例外
        };
        let classes = collect_media_type_classes(&[class_a.clone(), class_a.clone(), class_b]);
        assert_eq!(classes.len(), 2);
        let candidates = media_type_candidates(&classes);
        assert_eq!(
            candidates,
            [
                val("MediaType", "MediaType.audio"),
                val("MediaType", "MediaType(0)"),
                val("int", "0"),
            ]
        );
        // クラスが無ければ整数 0 だけ
        assert_eq!(media_type_candidates(&[]), [val("int", "0")]);
    }
}
