//! MIQ (引用画像) の純粋ロジック (Discord 非依存・Pillow 非依存)。
//!
//! 元: core/general/miq/ (miq.py / miq_styles.py / miq_cards.py /
//!     miq_line.py / miq_ui.py)
//!
//! 構成:
//! - formats: フォーマット/テーマ/フォント定義、定数、フォーマット解決
//!   (miq_resolve_format)、生成経路とファイル名の決定
//!   (_miq_build_file の分岐)、GIF のフレーム間引き計画
//! - text: テキスト整形 (_miq_display_text / _miq_clean_text)、
//!   絵文字単位 (split_units / unit_bases)、折り返しとフィット
//!   (文字単位・単位ベース・グラス風・縦書き)、色計算 (mix/lum/contrast)
//! - deterministic: 本文 MD5 ハッシュから決定的に決まる値
//!   (音楽の再生時間、X のカウント、トレカのレアリティ表と
//!   ★/ATK/DEF、チケットの配色表と No./座席) と重み付き抽選
//! - prefs: ユーザー設定の解釈と保存整形 (miq_get_prefs /
//!   miq_save_prefs の整形規則)、描画引数への変換、クールダウン、
//!   トリガー判定、設定パネルの文面
//! - line: LINE風のセグメント分割と原子化、メディア判定、
//!   日時整形 (JST)、アゴ合成の抽選と配置計算
//! - json: 同梱の最小 JSON 型 (設定の解釈用)
//!
//! 対象外 (配線・描画側の責務):
//! - Pillow による画像描画そのもの (全 render_miq_* と単位の実描画)
//! - フォント探索 (実在確認・読み込み・日本語カバレッジ判定)。
//!   探索候補のデータは formats に保持する
//! - フォント実測 (文字幅・絵文字幅)。text の UnitMetrics /
//!   計測クロージャとして呼び出し側が注入する
//! - 設定ファイルの読み書き、Discord のパネル/View、
//!   LINE風の返信チェーン取得 (miq_collect_line_chain)
//!
//! Python 版との主な差分:
//! - 乱数列は一致しない (random.choice / random.Random の列は再現せず、
//!   分布・範囲・重みは同一)。ただし MD5 ハッシュ由来の決定的値
//!   (再生時間・★数・ATK/DEF・座席等) は完全一致する
//! - _miq_rng の乱数列は再現しないが、種 (seed) の導出値は一致する
//! - remove_markdown は discord.py 2.7.1 の正規表現を手書きで再現した。
//!   \d / \w は Unicode の数値/英数字で近似している (実入力は ASCII 前提)
//! - prefs の theme/format に非文字列 (リスト等) が入っている場合、
//!   Python 版は `in` 判定で TypeError になるが、こちらは無視して
//!   既定値に倒す
//! - 日時は Unix 秒で受け、naive は JST の壁時計として解釈する

pub mod deterministic;
pub mod formats;
pub mod json;
pub mod line;
pub mod prefs;
pub mod text;

pub use deterministic::{
    card_atk_def, card_frame_stops, card_star_count, fmt_play_time, hash_int, md5, md5_hex,
    music_times, pick_card_rarity, pick_ticket_palette, pick_weighted_index, rng_seed, ticket_no,
    ticket_seat, xpost_counts, CARD_RARITIES, TICKET_PALETTES,
};
pub use formats::{
    asset_font_key, format_known, format_label, gif_byte_limit, gif_frame_plan, is_dated_format,
    output_filename, resolve_format_str, resolve_format_value, route_for_format, theme_known,
    theme_label, BuildRoute, FontCandidateKind, FontDef, MIQ_COOLDOWN, MIQ_DATED_FORMATS,
    MIQ_EMOJI_PATHS, MIQ_EMOJI_SIZE, MIQ_FONT_DEFS, MIQ_FORMATS, MIQ_GIF_MAX_FRAMES, MIQ_H,
    MIQ_JP_PROBE, MIQ_LINE_MAX_IMAGES, MIQ_LINE_MAX_MESSAGES, MIQ_MAX_CHARS, MIQ_NEW_H, MIQ_NEW_W,
    MIQ_RANDOM_POOL, MIQ_SYMBOL_PATHS, MIQ_THEMES, MIQ_W,
};
pub use line::{
    ago_geometry, ago_should_apply, date_str, entry_atoms, fit_media, is_image_attachment,
    line_message_has_media, line_time_str, output_can_manage, split_segments, sticker_renderable,
    wrap_atoms, AgoCorner, AgoGeometry, Atom, AtomMetrics, Segment, TimeInput, MIQ_AGO_RARE_RATE,
};
pub use prefs::{
    clean_prefs_for_save, current_font_key, default_prefs_json, get_prefs, is_miq_trigger,
    is_refusing, refuse_summary, render_options, save_action, settings_summary, FontOption,
    MiqCooldown, MiqPrefs, RenderOptions, SaveAction, MIQ_OUTPUT_TIMEOUT, MIQ_TOGGLES,
};
pub use text::{
    clean_text, contrast, display_text, fit, fit_units, fit_vertical, glass_wrap, lum, mix,
    remove_markdown, split_units, truncate_units, unit_bases, units_width, vertical_columns, wrap,
    wrap_units, Rgb, UnitMetrics,
};
