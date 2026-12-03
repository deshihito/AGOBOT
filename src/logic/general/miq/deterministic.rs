//! 本文ハッシュから決定的に決まる生成値と、重み付き抽選の表。
//!
//! 元: core/general/miq/miq_styles.py の _miq_hash_int / _miq_rng (種導出) /
//!     _miq_date_str 以外の決定的計算、render_miq_music_png の再生時間、
//!     render_miq_xpost_png のアクション数、
//!     core/general/miq/miq_cards.py の _MIQ_CARD_RARITIES /
//!     _MIQ_CARD_FRAME_STOPS / _miq_pick_card_rarity /
//!     _MIQ_TICKET_PALETTES / _miq_pick_ticket_palette と
//!     トレカの ★数・ATK/DEF、チケットの No./座席の導出。
//!
//! Python 版は hashlib.md5 を使うため、MD5 は依存追加を避けて
//! このモジュール内に自前実装した (RFC 1321)。

use rand::Rng;

use super::text::Rgb;

// ------------------------------------------------------------
// MD5 (RFC 1321)
// ------------------------------------------------------------

const MD5_S: [u32; 64] = [
    7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9,
    14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15,
    21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
];

const MD5_K: [u32; 64] = [
    0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
    0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
    0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
    0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
    0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
    0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
    0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
    0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
];

/// MD5 ダイジェスト (16バイト)。
pub fn md5(data: &[u8]) -> [u8; 16] {
    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    for chunk in msg.as_chunks::<64>().0 {
        let mut m = [0u32; 16];
        for (i, w) in m.iter_mut().enumerate() {
            *w = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let tmp = f.wrapping_add(a).wrapping_add(MD5_K[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(tmp.rotate_left(MD5_S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..16].copy_from_slice(&d0.to_le_bytes());
    out
}

/// MD5 の16進ダイジェスト文字列 (hashlib.md5(...).hexdigest())。
pub fn md5_hex(data: &[u8]) -> String {
    md5(data).iter().map(|b| format!("{b:02x}")).collect()
}

// ------------------------------------------------------------
// ハッシュ由来の決定的値 (miq_styles.py)
// ------------------------------------------------------------

/// 本文+ソルトから決定的な整数を作る (_miq_hash_int)。
/// レアリティや ATK/DEF、座席番号用。
pub fn hash_int(text: &str, salt: &str) -> u32 {
    let digest = md5_hex(format!("{salt}:{text}").as_bytes());
    u32::from_str_radix(&digest[..8], 16).unwrap()
}

/// 本文+ソルトから決定的乱数の種を作る (_miq_rng の種導出)。
/// Python 版は random.Random(seed) の列を使うが、列そのものは
/// 再現しない (星の散布やバーコードの分布・範囲は同一)。
pub fn rng_seed(text: &str, salt: &str) -> u64 {
    let digest = md5(format!("{salt}:{text}").as_bytes());
    u64::from_be_bytes(digest[..8].try_into().unwrap())
}

/// 音楽再生風の再生時間 (render_miq_music_png)。
/// 総時間は本文ハッシュから 120〜240 秒、経過はその 52%。
/// 戻り値は (総秒数, 経過秒数)。
pub fn music_times(text: &str) -> (i64, i64) {
    let digest = md5_hex(text.as_bytes());
    let total = 120 + (i64::from_str_radix(&digest[..6], 16).unwrap() % 121);
    let elapsed = (total as f64 * 0.52) as i64;
    (total, elapsed)
}

/// 秒を "m:ss" に整形する (render_miq_music_png の _fmt)。
pub fn fmt_play_time(sec: i64) -> String {
    format!("{}:{:02}", sec / 60, sec % 60)
}

/// X投稿風のアクション行の数字 (render_miq_xpost_png)。
/// 本文ハッシュから決定的に生成する [返信, リポスト, いいね, 表示数]。
pub fn xpost_counts(text: &str) -> [String; 4] {
    let digest = md5_hex(text.as_bytes());
    let nums: Vec<u32> = (0..4)
        .map(|i| u32::from_str_radix(&digest[i * 4..(i + 1) * 4], 16).unwrap())
        .collect();
    [
        comma(nums[0] % 1000),
        comma(nums[1] % 5000),
        comma(nums[2] % 20000),
        if !nums[3].is_multiple_of(3) {
            format!("{}万", nums[3] % 900 + 1)
        } else {
            comma(nums[3] % 100000)
        },
    ]
}

/// Python の f"{n:,}" (3桁区切り)。
fn comma(n: u32) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::new();
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(*b as char);
    }
    out
}

// ------------------------------------------------------------
// トレカ (miq_cards.py)
// ------------------------------------------------------------

/// トレカのレアリティ段階 (生成ごとに重み付き抽選する隠し要素。
/// 設定には出さない)。(重み, ★数の (下限, 上限), ATK/DEF レンジ補正倍率, 枠キー)
pub const CARD_RARITIES: &[(u32, (i64, i64), f64, &str)] = &[
    (70, (1, 3), 1.0, "normal"),
    (20, (3, 4), 1.6, "rare"),
    (7, (4, 5), 2.4, "super"),
    (3, (5, 5), 3.6, "ultra"),
];

/// レアリティ段階ごとのカード枠グラデーション (色 stops)。
pub fn card_frame_stops(frame_key: &str) -> Option<&'static [Rgb]> {
    match frame_key {
        "normal" => Some(&[
            (255, 80, 120),
            (255, 170, 40),
            (250, 235, 90),
            (90, 220, 120),
            (70, 170, 255),
            (170, 100, 255),
        ]),
        "rare" => Some(&[
            (70, 140, 255),
            (60, 200, 255),
            (140, 240, 255),
            (80, 160, 255),
            (150, 120, 255),
            (50, 110, 240),
        ]),
        "super" => Some(&[
            (255, 216, 92),
            (255, 178, 40),
            (255, 242, 175),
            (232, 164, 32),
            (255, 205, 80),
            (214, 144, 24),
        ]),
        "ultra" => Some(&[
            (255, 40, 110),
            (255, 150, 0),
            (255, 255, 40),
            (40, 255, 110),
            (0, 190, 255),
            (190, 60, 255),
        ]),
        _ => None,
    }
}

/// 重み付き抽選のインデックス (random.choices の累積重み bisect 相当)。
/// roll は [0, 1) の一様乱数。
pub fn pick_weighted_index(weights: &[u32], roll: f64) -> usize {
    let total: u32 = weights.iter().sum();
    let x = roll * total as f64;
    let mut cum = 0.0f64;
    for (i, w) in weights.iter().enumerate() {
        cum += *w as f64;
        if cum > x {
            return i;
        }
    }
    weights.len() - 1
}

/// トレカのレアリティ抽選 (_miq_pick_card_rarity)。
/// 戻り値は CARD_RARITIES の要素。
pub fn pick_card_rarity(rng: &mut impl Rng) -> &'static (u32, (i64, i64), f64, &'static str) {
    let weights: Vec<u32> = CARD_RARITIES.iter().map(|r| r.0).collect();
    &CARD_RARITIES[pick_weighted_index(&weights, rng.gen::<f64>())]
}

/// トレカの ★数 (本文ハッシュから決定的)。
pub fn card_star_count(text: &str, star_lo: i64, star_hi: i64) -> i64 {
    star_lo + (hash_int(text, "card-stars") % (star_hi - star_lo + 1) as u32) as i64
}

/// トレカの ATK/DEF (本文ハッシュから決定的)。
/// 上位レアリティでは stat_mult でレンジを引き上げる。
pub fn card_atk_def(text: &str, stat_mult: f64) -> (i64, i64) {
    let mut atk = 100 + (hash_int(text, "card-atk") % 9900) as i64;
    let mut dfn = 100 + (hash_int(text, "card-def") % 9900) as i64;
    if stat_mult != 1.0 {
        atk = 9999.min(100 + ((atk - 100) as f64 * stat_mult) as i64);
        dfn = 9999.min(100 + ((dfn - 100) as f64 * stat_mult) as i64);
    }
    (atk, dfn)
}

// ------------------------------------------------------------
// チケット (miq_cards.py)
// ------------------------------------------------------------

/// チケットの配色バリエーション (生成ごとに重み付き抽選する隠し要素。
/// 設定には出さない)。(重み, 背景, 帯, チケット地, アクセント)
pub const TICKET_PALETTES: &[(u32, Rgb, Rgb, Rgb, Rgb)] = &[
    (
        52,
        (37, 41, 17),
        (96, 104, 44),
        (246, 242, 230),
        (84, 90, 38),
    ),
    (
        12,
        (46, 22, 22),
        (150, 44, 44),
        (248, 238, 232),
        (150, 44, 44),
    ),
    (
        12,
        (16, 28, 48),
        (44, 84, 150),
        (236, 242, 250),
        (44, 84, 150),
    ),
    (
        12,
        (34, 20, 52),
        (106, 62, 160),
        (242, 238, 250),
        (106, 62, 160),
    ),
    (
        7,
        (16, 16, 16),
        (24, 24, 24),
        (240, 234, 214),
        (148, 114, 40),
    ),
    (
        5,
        (66, 30, 48),
        (214, 96, 140),
        (252, 240, 246),
        (196, 70, 118),
    ),
];

/// チケットの配色抽選 (_miq_pick_ticket_palette)。
pub fn pick_ticket_palette(rng: &mut impl Rng) -> &'static (u32, Rgb, Rgb, Rgb, Rgb) {
    let weights: Vec<u32> = TICKET_PALETTES.iter().map(|p| p.0).collect();
    &TICKET_PALETTES[pick_weighted_index(&weights, rng.gen::<f64>())]
}

/// チケット番号 "No.xxxxxx" (本文ハッシュから決定的)。
pub fn ticket_no(text: &str) -> String {
    format!("No.{}", 100000 + hash_int(text, "ticket-no") % 900000)
}

/// チケット座席 "A-1" 形式 (本文ハッシュから決定的)。
pub fn ticket_seat(text: &str) -> String {
    let row = (b'A' + (hash_int(text, "ticket-seat") % 26) as u8) as char;
    let num = 1 + hash_int(text, "ticket-seat2") % 20;
    format!("{row}-{num}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    /// オラクルの hash_cases: ["テスト本文", "", "hello", "あ"*50, "別の文"]
    fn texts() -> Vec<String> {
        vec![
            "テスト本文".to_string(),
            String::new(),
            "hello".to_string(),
            "あ".repeat(50),
            "別の文".to_string(),
        ]
    }

    #[test]
    fn md5_known_vectors() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            md5_hex("The quick brown fox jumps over the lazy dog".as_bytes()),
            "9e107d9d372bb6826bd81d3542a419d6"
        );
    }

    #[test]
    fn hash_int_matches_python() {
        // オラクル: _miq_hash_int の実測
        let cases: Vec<(&str, [u32; 5])> = vec![
            (
                "card-stars",
                [725636693, 3356585413, 3214114684, 2074609127, 3966565379],
            ),
            (
                "card-atk",
                [945297143, 3758347577, 963024253, 2889341663, 2723997923],
            ),
            (
                "card-def",
                [514443067, 187983589, 1231572932, 2822444666, 1070943441],
            ),
            (
                "ticket-no",
                [561323442, 393015547, 2884938271, 4186138260, 2810983198],
            ),
            (
                "ticket-seat",
                [1367294035, 196009363, 2038861382, 4114442681, 928277029],
            ),
            (
                "ticket-seat2",
                [1063862807, 2986183677, 1788134696, 495598865, 845387888],
            ),
        ];
        for (salt, wants) in cases {
            for (t, want) in texts().iter().zip(wants) {
                assert_eq!(hash_int(t, salt), want, "salt={salt} text={t}");
            }
        }
        // _miq_rng の種導出
        assert_eq!(rng_seed("テスト", "pixel-stars"), 9489585380632660215);
        assert_eq!(rng_seed("abc", "card-bg"), 11541248534222906443);
        assert_eq!(rng_seed("", "ticket-barcode"), 13887263116066296478);
    }

    #[test]
    fn music_and_xpost_match_python() {
        // オラクル: 再生時間と X カウントの実測
        let music: [(i64, i64); 5] = [(176, 91), (231, 120), (204, 106), (234, 121), (226, 117)];
        for (t, want) in texts().iter().zip(music) {
            assert_eq!(music_times(t), want, "text={t}");
        }
        assert_eq!(fmt_play_time(0), "0:00");
        assert_eq!(fmt_play_time(62), "1:02");
        assert_eq!(fmt_play_time(240), "4:00");
        assert_eq!(fmt_play_time(3599), "59:59");

        let xpost: [[&str; 4]; 5] = [
            ["116", "3,783", "18,556", "32,040"],
            ["301", "1,057", "16,608", "573万"],
            ["873", "1,426", "8,203", "71万"],
            ["472", "3,459", "6,408", "822万"],
            ["160", "3,516", "12,951", "164万"],
        ];
        for (t, want) in texts().iter().zip(xpost) {
            assert_eq!(xpost_counts(t), want, "text={t}");
        }
    }

    #[test]
    fn card_values_match_python() {
        // オラクル: ★数と ATK/DEF の実測
        let star_ranges = [(1, 3), (3, 4), (4, 5), (5, 5)];
        let stars: [i64; 20] = [3, 4, 5, 5, 2, 4, 5, 5, 2, 3, 4, 5, 3, 4, 5, 5, 3, 4, 5, 5];
        let mut idx = 0;
        for t in texts().iter().map(|s| s.as_str()) {
            for (lo, hi) in star_ranges {
                assert_eq!(
                    card_star_count(t, lo, hi),
                    stars[idx],
                    "text={t} range={lo}-{hi}"
                );
                idx += 1;
            }
        }
        let stats: [(i64, i64); 20] = [
            (5643, 9467),
            (8968, 9999),
            (9999, 9999),
            (9999, 9999),
            (777, 2489),
            (1183, 3922),
            (1724, 5833),
            (2537, 8700),
            (1853, 3132),
            (2904, 4951),
            (4307, 7376),
            (6410, 9999),
            (6963, 4266),
            (9999, 6765),
            (9999, 9999),
            (9999, 9999),
            (3123, 1141),
            (4936, 1765),
            (7355, 2598),
            (9999, 3847),
        ];
        let mut idx = 0;
        for t in texts().iter().map(|s| s.as_str()) {
            for mult in [1.0, 1.6, 2.4, 3.6] {
                assert_eq!(card_atk_def(t, mult), stats[idx], "text={t} mult={mult}");
                idx += 1;
            }
        }
        // レアリティ表と枠グラデーションの形
        assert_eq!(CARD_RARITIES.len(), 4);
        assert_eq!(CARD_RARITIES[3], (3, (5, 5), 3.6, "ultra"));
        assert_eq!(card_frame_stops("normal").unwrap().len(), 6);
        assert_eq!(card_frame_stops("ultra").unwrap()[0], (255, 40, 110));
        assert!(card_frame_stops("bogus").is_none());
    }

    #[test]
    fn ticket_values_match_python() {
        // オラクル: No. と座席の実測
        let nos = [
            "No.723442",
            "No.715547",
            "No.538271",
            "No.338260",
            "No.383198",
        ];
        for (t, want) in texts().iter().zip(nos) {
            assert_eq!(ticket_no(t), want, "text={t}");
        }
        let seats = ["D-8", "R-18", "M-17", "L-6", "R-9"];
        for (t, want) in texts().iter().zip(seats) {
            assert_eq!(ticket_seat(t), want, "text={t}");
        }
        assert_eq!(TICKET_PALETTES.len(), 6);
        assert_eq!(TICKET_PALETTES[0].0, 52);
    }

    #[test]
    fn weighted_pick_boundaries() {
        // random.choices 相当: 累積重みの bisect
        let w = [70, 20, 7, 3];
        assert_eq!(pick_weighted_index(&w, 0.0), 0);
        assert_eq!(pick_weighted_index(&w, 0.6999), 0);
        assert_eq!(pick_weighted_index(&w, 0.7), 1);
        assert_eq!(pick_weighted_index(&w, 0.9), 2);
        assert_eq!(pick_weighted_index(&w, 0.97), 3);
        assert_eq!(pick_weighted_index(&w, 0.9999), 3);
        // 抽選が表の範囲に収まること
        let mut rng = StdRng::seed_from_u64(7);
        for _ in 0..100 {
            let r = pick_card_rarity(&mut rng);
            assert!(CARD_RARITIES.iter().any(|c| c.3 == r.3));
            let p = pick_ticket_palette(&mut rng);
            assert!(TICKET_PALETTES.iter().any(|c| c.0 == p.0));
        }
    }
}
