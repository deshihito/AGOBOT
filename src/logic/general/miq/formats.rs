//! MIQ のフォーマット/テーマ定義・定数・フォーマット解決と生成経路の決定。
//!
//! 元: core/general/miq/miq.py (MIQ_FORMATS / MIQ_RANDOM_POOL / MIQ_THEMES /
//!     _MIQ_FONT_DEFS / miq_resolve_format)、
//!     core/general/miq/miq_styles.py (render_miq_gif のフレーム計画)、
//!     core/general/miq/miq_line.py (_MIQ_FORMAT_RENDERERS /
//!     _MIQ_DATED_FORMATS / _miq_build_file の分岐)。
//! 絵文字の一部は core/support/emojis.py のアプリ絵文字
//! (DICE / MUSIC / GAME / AGO_TICKET / BOOK) をそのまま転記した。
//!
//! フォント探索そのもの (ファイル存在確認・Pillow 読み込み・日本語
//! カバレッジ判定) はファイルシステム依存のため対象外とし、探索候補の
//! データだけを保持する。実際の探索は配線側が FontDef を解釈して行う。

use rand::Rng;

use super::json::Json;

// ------------------------------------------------------------
// 基本定数 (miq.py)
// ------------------------------------------------------------

/// 従来フォーマット (quote) のキャンバス幅。
pub const MIQ_W: i64 = 1200;
/// 従来フォーマット (quote) のキャンバス高さ。
pub const MIQ_H: i64 = 630;
/// 新フォーマット (漫画風/音楽再生風/LINE風 等) のキャンバス幅。
pub const MIQ_NEW_W: i64 = 1200;
/// 新フォーマット (漫画風/音楽再生風/LINE風 等) のキャンバス高さ。
pub const MIQ_NEW_H: i64 = 675;
/// 引用テキストの最大文字数。
pub const MIQ_MAX_CHARS: usize = 400;
/// MIQ 生成のクールダウン秒数。
pub const MIQ_COOLDOWN: f64 = 3.0;
/// GIF 引用で使う最大フレーム数。
pub const MIQ_GIF_MAX_FRAMES: usize = 24;
/// LINE風で遡れる件数 (対象メッセージを含む)。
pub const MIQ_LINE_MAX_MESSAGES: usize = 4;
/// LINE風で1メッセージに合成する写真の最大枚数。
pub const MIQ_LINE_MAX_IMAGES: usize = 2;
/// 絵文字フォント (Noto Color Emoji) の読み込みサイズ。
pub const MIQ_EMOJI_SIZE: i64 = 109;
/// 日本語カバレッジ判定のプローブ文字列。
pub const MIQ_JP_PROBE: &str = "あア漢字かなカナ、。";

// ------------------------------------------------------------
// フォーマット定義 (miq.py MIQ_FORMATS)
// ------------------------------------------------------------

/// フォーマット定義: (キー, 表示名, 絵文字)。
/// "random" は保存値としての仮想フォーマットで、生成ごとに
/// MIQ_RANDOM_POOL から実フォーマットを1つ選ぶ。未設定ユーザーの既定も random。
pub const MIQ_FORMATS: &[(&str, &str, &str)] = &[
    ("random", "ランダム", "<:dice:1561710962208280690>"),
    ("quote", "引用 (従来)", "🖼️"),
    ("manga", "漫画風", "💥"),
    ("music", "音楽再生風", "<:music:1561710964238450809>"),
    ("line", "LINE風", "💬"),
    ("news", "ニュース速報風", "📺"),
    ("xpost", "X投稿風", "🐦"),
    ("rpg", "RPG風", "<:game:1564624331663745034>"),
    ("blueprint", "設計図風", "📐"),
    ("pixel", "レトロゲーム風", "👾"),
    ("card", "トレカ風", "🎴"),
    ("neon", "ネオン風", "🌃"),
    ("dark", "ダーク風", "🎬"),
    ("pop", "ポップ風", "💛"),
    ("pastel", "パステル風", "🌸"),
    ("ticket", "チケット風", "<:AGO_TICKET:1562021130259275778>"),
    ("note", "ノート風", "📓"),
    ("pair", "ペアハート風", "💞"),
    ("versus", "VS対決風", "⚔️"),
    ("luxury", "ゴールド縦書き風", "👑"),
    ("tate", "和風縦書き風", "🎋"),
    ("novel", "小説風", "<:book:1564624329889681418>"),
    ("glass", "グラスカード風", "💠"),
];

/// ランダムで選ばれる単体メッセージ系フォーマット。
/// line / pair / versus (返信チェーン前提) と random 自身は絶対に含めない。
pub const MIQ_RANDOM_POOL: &[&str] = &[
    "quote",
    "manga",
    "music",
    "news",
    "xpost",
    "rpg",
    "blueprint",
    "pixel",
    "card",
    "neon",
    "dark",
    "pop",
    "pastel",
    "ticket",
    "note",
    "luxury",
    "tate",
    "novel",
    "glass",
];

/// フォーマットキーが定義済みか (random を含む)。
pub fn format_known(key: &str) -> bool {
    MIQ_FORMATS.iter().any(|(k, _, _)| *k == key)
}

/// フォーマットの表示名。未知キーは None。
pub fn format_label(key: &str) -> Option<&'static str> {
    MIQ_FORMATS
        .iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, l, _)| *l)
}

/// 保存値 (prefs の "format" または format 文字列そのもの) を
/// 実フォーマットに解決する (miq_resolve_format)。
///
/// "random" なら MIQ_RANDOM_POOL から1つ選ぶ (line は選ばれない)。
/// それ以外はそのまま返し、不正値は "quote" にフォールバックする。
/// 生成経路ごとに1回だけ呼ぶこと。
pub fn resolve_format_value(value: &Json, rng: &mut impl Rng) -> String {
    let fmt = match value {
        Json::Obj(_) => value.get("format").and_then(|v| v.as_str()),
        Json::Str(s) => Some(s.as_str()),
        _ => None,
    };
    resolve_format_str(fmt, rng)
}

/// 文字列版の miq_resolve_format。
pub fn resolve_format_str(fmt: Option<&str>, rng: &mut impl Rng) -> String {
    match fmt {
        Some("random") => MIQ_RANDOM_POOL[rng.gen_range(0..MIQ_RANDOM_POOL.len())].to_string(),
        Some(f) if format_known(f) => f.to_string(),
        _ => "quote".to_string(),
    }
}

// ------------------------------------------------------------
// テーマ定義 (miq.py MIQ_THEMES)
// ------------------------------------------------------------

/// テーマ定義: (キー, 表示名, 絵文字, 背景色, 文字色)。
pub type ThemeDef = (
    &'static str,
    &'static str,
    &'static str,
    (u8, u8, u8),
    (u8, u8, u8),
);

/// miq.py の MIQ_THEMES の転記。
pub const MIQ_THEMES: &[ThemeDef] = &[
    (
        "bw",
        "Black/White (default)",
        "🖤",
        (0, 0, 0),
        (255, 255, 255),
    ),
    ("wb", "White/Black", "🤍", (255, 255, 255), (0, 0, 0)),
    ("navy", "Navy/Ice", "💙", (9, 16, 38), (214, 232, 255)),
    ("rose", "Wine/Rose", "❤️", (46, 8, 20), (255, 224, 232)),
    ("forest", "Forest/Mint", "💚", (8, 30, 22), (212, 255, 232)),
    ("sepia", "Paper/Brown", "🤎", (244, 235, 214), (62, 42, 22)),
];

/// テーマキーが定義済みか。
pub fn theme_known(key: &str) -> bool {
    MIQ_THEMES.iter().any(|(k, _, _, _, _)| *k == key)
}

/// テーマの表示名。未知キーは None。
pub fn theme_label(key: &str) -> Option<&'static str> {
    MIQ_THEMES
        .iter()
        .find(|(k, _, _, _, _)| *k == key)
        .map(|(_, l, _, _, _)| *l)
}

// ------------------------------------------------------------
// フォント定義 (miq.py _MIQ_FONT_DEFS / 探索パス)
// ------------------------------------------------------------

/// フォント探索候補の種別。探索 (実在確認) は配線側の責務。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontCandidateKind {
    /// 環境変数 (値がパスそのもの)。空文字なら次の候補へ。
    Env,
    /// リポジトリ assets/fonts/ 配下のファイル名。
    Asset,
    /// 絶対パス (OS 標準パス、~ や %LOCALAPPDATA% を含むものは未展開のまま保持)。
    Abs,
    /// リポジトリ同梱の font.ttf。
    RepoFont,
}

/// フォント定義: (キー, 表示名, 探索候補)。見つかったものだけが選択肢に出る。
/// 環境変数は MIQ_FONT_<KEY大文字> でパスを指定できる。
pub struct FontDef {
    pub key: &'static str,
    pub label: &'static str,
    pub candidates: &'static [(FontCandidateKind, &'static str)],
}

use FontCandidateKind::{Abs, Asset, Env, RepoFont};

/// miq.py の _MIQ_FONT_DEFS の転記。
pub const MIQ_FONT_DEFS: &[FontDef] = &[
    FontDef {
        key: "mplus",
        label: "M PLUS Rounded 1c",
        candidates: &[
            (Env, "MIQ_FONT_MPLUS"),
            (Asset, "MPLUSRounded1c-Medium.ttf"),
            (Asset, "MPLUSRounded1c-Regular.ttf"),
            (Asset, "MPLUSRounded1c-Bold.ttf"),
            (Asset, "mplus.ttf"),
            (
                Abs,
                "/usr/share/fonts/truetype/mplus/MPLUSRounded1c-Medium.ttf",
            ),
            (
                Abs,
                "/usr/share/fonts/truetype/mplus/MPLUSRounded1c-Regular.ttf",
            ),
            (
                Abs,
                "/usr/share/fonts/truetype/google-fonts/MPLUSRounded1c-Medium.ttf",
            ),
            (Abs, "C:/Windows/Fonts/MPLUSRounded1c-Medium.ttf"),
            (
                Abs,
                "%LOCALAPPDATA%/Microsoft/Windows/Fonts/MPLUSRounded1c-Medium.ttf",
            ),
            (Abs, "~/.local/share/fonts/MPLUSRounded1c-Medium.ttf"),
        ],
    },
    FontDef {
        key: "notosans",
        label: "Noto Sans JP",
        candidates: &[
            (Env, "MIQ_FONT_NOTOSANS"),
            (Asset, "NotoSansJP-Regular.ttf"),
            (Asset, "NotoSansJP-Medium.ttf"),
            (Asset, "NotoSansJP[wght].ttf"),
            (
                Abs,
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            ),
            (
                Abs,
                "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
            ),
            (Abs, "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc"),
            (
                Abs,
                "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
            ),
            (
                Abs,
                "/usr/share/fonts/opentype/noto/NotoSansCJKjp-Regular.otf",
            ),
        ],
    },
    FontDef {
        key: "notoserif",
        label: "Noto Serif JP",
        candidates: &[
            (Env, "MIQ_FONT_NOTOSERIF"),
            (Asset, "NotoSerifJP-Regular.ttf"),
            (Asset, "NotoSerifJP-Medium.ttf"),
            (Asset, "NotoSerifJP[wght].ttf"),
            (
                Abs,
                "/usr/share/fonts/opentype/noto/NotoSerifCJK-Regular.ttc",
            ),
            (Abs, "/usr/share/fonts/truetype/noto/NotoSerifCJK-Bold.ttc"),
            (
                Abs,
                "/usr/share/fonts/truetype/noto/NotoSerifCJK-Regular.ttc",
            ),
            (Abs, "/usr/share/fonts/noto-cjk/NotoSerifCJK-Regular.ttc"),
            (
                Abs,
                "/usr/share/fonts/opentype/noto/NotoSerifCJKjp-Regular.otf",
            ),
        ],
    },
    FontDef {
        key: "yugothic",
        label: "游ゴシック",
        candidates: &[
            (Abs, "C:/Windows/Fonts/YuGothM.ttc"),
            (Abs, "C:/Windows/Fonts/YuGothR.ttc"),
            (Abs, "/System/Library/Fonts/Supplemental/YuGothic.ttc"),
        ],
    },
    FontDef {
        key: "meiryo",
        label: "メイリオ",
        candidates: &[(Abs, "C:/Windows/Fonts/meiryo.ttc")],
    },
    FontDef {
        key: "hiragino",
        label: "ヒラギノ角ゴ",
        candidates: &[
            (Abs, "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc"),
            (Abs, "/System/Library/Fonts/ヒラギノ角ゴシック W6.ttc"),
        ],
    },
    FontDef {
        key: "hachi",
        label: "Hachi Maru Pop (リポジトリ同梱)",
        candidates: &[(Env, "MIQ_FONT_HACHI"), (RepoFont, "font.ttf")],
    },
];

/// 絵文字フォントの探索候補 (miq.py _MIQ_EMOJI_PATHS)。
/// 先頭2件はリポジトリルート相対、残りは絶対パス。
pub const MIQ_EMOJI_PATHS: &[&str] = &[
    "assets/fonts/NotoColorEmoji.ttf",
    "assets/fonts/emoji.ttf",
    "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
    "/usr/share/fonts/truetype/noto/NotoColorEmoji-Regular.ttf",
];

/// 記号フォントの探索候補 (miq.py _MIQ_SYMBOL_PATHS)。
pub const MIQ_SYMBOL_PATHS: &[&str] = &[
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansSymbols-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
];

/// assets/fonts/ に置かれたフォントのキー導出
/// (_miq_discover_asset_fonts のキー生成規則)。
/// ファイル名の stem を小文字化し、[a-z0-9] 以外の連続を "_" に潰し、
/// 前後の "_" を落とす。空になれば "asset"。
pub fn asset_font_key(stem: &str) -> String {
    let mut out = String::new();
    let mut in_sep = false;
    for c in stem.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if in_sep && !out.is_empty() {
                out.push('_');
            }
            in_sep = false;
            out.push(c);
        } else {
            in_sep = true;
        }
    }
    if out.is_empty() {
        "asset".to_string()
    } else {
        out
    }
}

// ------------------------------------------------------------
// レンダラ登録表と生成経路 (miq_line.py)
// ------------------------------------------------------------

/// 単体メッセージ系レンダラが登録されているフォーマット
/// (_MIQ_FORMAT_RENDERERS のキー集合)。
pub const MIQ_RENDERER_KEYS: &[&str] = &[
    "manga",
    "music",
    "news",
    "xpost",
    "rpg",
    "blueprint",
    "pixel",
    "card",
    "neon",
    "dark",
    "pop",
    "pastel",
    "ticket",
    "note",
    "luxury",
    "tate",
    "novel",
    "glass",
];

/// 日付 (対象メッセージの作成日) を date_str として受け取るフォーマット
/// (_MIQ_DATED_FORMATS)。
pub const MIQ_DATED_FORMATS: &[&str] = &["blueprint", "card", "ticket"];

/// そのフォーマットが date_str を受け取るか。
pub fn is_dated_format(fmt: &str) -> bool {
    MIQ_DATED_FORMATS.contains(&fmt)
}

/// _miq_build_file の分岐に対応する生成経路。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildRoute {
    /// LINE風 (返信チェーン前提。単体呼び出しでは1件で描く)。
    Line,
    /// ペアハート風。
    Pair,
    /// VS対決風。
    Versus,
    /// _MIQ_FORMAT_RENDERERS に登録された単体フォーマット。
    Styled,
    /// 従来の引用画像 (quote)。GIF アニメーションの分岐を含む。
    Quote,
}

/// 実フォーマットから生成経路を決める。
pub fn route_for_format(fmt: &str) -> BuildRoute {
    match fmt {
        "line" => BuildRoute::Line,
        "pair" => BuildRoute::Pair,
        "versus" => BuildRoute::Versus,
        f if MIQ_RENDERER_KEYS.contains(&f) => BuildRoute::Styled,
        _ => BuildRoute::Quote,
    }
}

/// 生成物のファイル名 (_miq_build_file の discord.File(filename=...))。
/// gif は Quote 経路でアニメーション GIF が上限内に収まった場合のみ true。
pub fn output_filename(route: BuildRoute, gif: bool) -> &'static str {
    match route {
        BuildRoute::Line => "quote-line.png",
        BuildRoute::Pair => "quote-pair.png",
        BuildRoute::Versus => "quote-versus.png",
        BuildRoute::Styled => "quote.png",
        BuildRoute::Quote => {
            if gif {
                "quote.gif"
            } else {
                "quote.png"
            }
        }
    }
}

/// GIF 生成のバイト上限。ギルドの filesize_limit の 90%
/// (未指定なら 8MiB の 90%)。Python の int() と同じく切り捨て。
pub fn gif_byte_limit(size_limit: Option<i64>) -> i64 {
    (size_limit.unwrap_or(8 * 1024 * 1024) as f64 * 0.9) as i64
}

/// GIF のフレーム間引き計画 (render_miq_gif の数式部分)。
/// 戻り値は (採用するフレームのインデックス列, 各フレームの表示時間ms列)。
/// フレーム数が MIQ_GIF_MAX_FRAMES を超える場合は stride ごとに間引き、
/// 表示時間は間引かれた分を合算し最小 20ms にする。
pub fn gif_frame_plan(durations: &[i64]) -> (Vec<usize>, Vec<i64>) {
    let n = durations.len();
    if n == 0 {
        return (Vec::new(), Vec::new());
    }
    let stride = n.div_ceil(MIQ_GIF_MAX_FRAMES).max(1);
    let mut idx = Vec::new();
    let mut durs = Vec::new();
    let mut i = 0;
    while i < n {
        idx.push(i);
        let end = (i + stride).min(n);
        durs.push(durations[i..end].iter().sum::<i64>().max(20));
        i += stride;
    }
    (idx, durs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn format_and_theme_tables() {
        // Python 原本 (miq.py) の実測: 23 フォーマット / pool 19 / テーマ 6
        assert_eq!(MIQ_FORMATS.len(), 23);
        assert_eq!(MIQ_RANDOM_POOL.len(), 19);
        assert_eq!(MIQ_THEMES.len(), 6);
        assert_eq!(
            MIQ_FORMATS[0],
            ("random", "ランダム", "<:dice:1561710962208280690>")
        );
        assert_eq!(format_label("ticket"), Some("チケット風"));
        assert_eq!(format_label("bogus"), None);
        // pool にチェーン前提フォーマットと random 自身は含まれない
        for f in ["line", "pair", "versus", "random"] {
            assert!(!MIQ_RANDOM_POOL.contains(&f));
        }
        assert_eq!(theme_label("navy"), Some("Navy/Ice"));
        assert!(theme_known("sepia"));
        assert!(!theme_known("bogus"));
        // レンダラ登録表と日付フォーマット
        assert_eq!(MIQ_RENDERER_KEYS.len(), 18);
        assert!(is_dated_format("card"));
        assert!(!is_dated_format("manga"));
    }

    #[test]
    fn resolve_format_matches_python() {
        // オラクル: miq_resolve_format の実測 (ランダム以外)
        let mut rng = StdRng::seed_from_u64(1);
        let cases: Vec<(Json, &str)> = vec![
            (Json::Str("quote".into()), "quote"),
            (Json::Str("line".into()), "line"),
            (Json::Str("bogus".into()), "quote"),
            (Json::Null, "quote"),
            (
                Json::Obj(vec![("format".into(), Json::Str("manga".into()))]),
                "manga",
            ),
            (
                Json::Obj(vec![("format".into(), Json::Str("bogus".into()))]),
                "quote",
            ),
            (Json::Obj(vec![]), "quote"),
            (Json::Int(42), "quote"),
        ];
        for (input, want) in cases {
            assert_eq!(resolve_format_value(&input, &mut rng), want);
        }
        // random は必ず pool の中から返る
        for _ in 0..50 {
            let got = resolve_format_str(Some("random"), &mut rng);
            assert!(MIQ_RANDOM_POOL.contains(&got.as_str()));
        }
    }

    #[test]
    fn asset_font_key_matches_python() {
        // オラクル: re.sub(r"[^a-z0-9]+", "_", stem.lower()).strip("_") or "asset"
        let cases = [
            ("MPLUSRounded1c-Bold", "mplusrounded1c_bold"),
            ("Noto Sans JP", "noto_sans_jp"),
            ("font", "font"),
            ("!!!", "asset"),
            ("A__B", "a_b"),
            ("日本語フォント", "asset"),
        ];
        for (stem, want) in cases {
            assert_eq!(asset_font_key(stem), want, "stem={stem}");
        }
    }

    #[test]
    fn routes_and_filenames() {
        assert_eq!(route_for_format("line"), BuildRoute::Line);
        assert_eq!(route_for_format("pair"), BuildRoute::Pair);
        assert_eq!(route_for_format("versus"), BuildRoute::Versus);
        assert_eq!(route_for_format("glass"), BuildRoute::Styled);
        assert_eq!(route_for_format("quote"), BuildRoute::Quote);
        assert_eq!(route_for_format("unknown"), BuildRoute::Quote);
        assert_eq!(output_filename(BuildRoute::Line, false), "quote-line.png");
        assert_eq!(output_filename(BuildRoute::Pair, false), "quote-pair.png");
        assert_eq!(
            output_filename(BuildRoute::Versus, false),
            "quote-versus.png"
        );
        assert_eq!(output_filename(BuildRoute::Styled, false), "quote.png");
        assert_eq!(output_filename(BuildRoute::Quote, true), "quote.gif");
        assert_eq!(output_filename(BuildRoute::Quote, false), "quote.png");
        // オラクル: int((8MiB) * 0.9) と int(10_000_000 * 0.9)
        assert_eq!(gif_byte_limit(None), 7_549_747);
        assert_eq!(gif_byte_limit(Some(10_000_000)), 9_000_000);
    }

    #[test]
    fn gif_frame_plan_matches_python() {
        // オラクル: render_miq_gif の stride / picked_durs の実測
        let (idx, d) = gif_frame_plan(&[100; 10]);
        assert_eq!(idx, (0..10).collect::<Vec<_>>());
        assert_eq!(d, vec![100; 10]);

        let (idx, d) = gif_frame_plan(&[80; 25]);
        assert_eq!(idx, vec![0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24]);
        assert_eq!(d.len(), 13);
        assert_eq!(d[0], 160);
        assert_eq!(d[12], 80);

        let (idx, d) = gif_frame_plan(&[50; 100]);
        assert_eq!(idx.len(), 20);
        assert!(d.iter().all(|&x| x == 250));

        let (idx, d) = gif_frame_plan(&[100]);
        assert_eq!(idx, vec![0]);
        assert_eq!(d, vec![100]);

        // 最小 20ms のクランプ
        let (_, d) = gif_frame_plan(&[5; 3]);
        assert_eq!(d, vec![20, 20, 20]);
        assert_eq!(gif_frame_plan(&[]), (vec![], vec![]));
    }
}
