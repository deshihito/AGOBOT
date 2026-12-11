//! MIQ のスタイル別レンダラ（トレカ・ネオン・ダーク・ポップ・パステル・チケット・ノート）。元 cogs/general.py から分割。

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: project import `common` has unresolved symbol(s): * (core/general/miq/miq_cards.py:5:0)

pub use crate::core::general::miq::miq::_miq_display_text;
pub use crate::core::general::miq::miq::_miq_emoji_font_path;
pub use crate::core::general::miq::miq::_miq_split_units;
pub use crate::core::general::miq::miq::_miq_unit_bases;
// UNIMPLEMENTED: project import `miq` has unresolved symbol(s): MIQ_NEW_H, MIQ_NEW_W, _miq_draw_name_units, _miq_draw_units_line, _miq_fallback_fonts, _miq_fit, _miq_fit_units, _miq_load_font, _miq_mix, _miq_open_avatar, _miq_render_emoji_unit, _miq_save_png, _miq_truncate_units, _miq_unit_font, _miq_unit_width, _miq_units_width, _miq_wrap_units (core/general/miq/miq_cards.py:6:0)

// UNIMPLEMENTED: project import `miq_styles` has unresolved symbol(s): _miq_circle_avatar, _miq_date_str, _miq_glow_lines, _miq_glow_lines_units, _miq_hash_int, _miq_heart, _miq_rng, _miq_rounded_avatar, _miq_special_font_path, _miq_star4, _miq_star5 (core/general/miq/miq_cards.py:14:0)

pub const _MIQ_CARD_RARITIES: (
    (i64, (i64, i64), f64, &str),
    (i64, (i64, i64), f64, &str),
    (i64, (i64, i64), f64, &str),
    (i64, (i64, i64), f64, &str),
) = (
    (70, (1, 3), 1.0, "normal"),
    (20, (3, 4), 1.6, "rare"),
    (7, (4, 5), 2.4, "super"),
    (3, (5, 5), 3.6, "ultra"),
);

pub const _MIQ_CARD_FRAME_STOPS: &[(&str, &[(i64, i64, i64)])] = &[
    (
        "normal",
        &[
            (255, 80, 120),
            (255, 170, 40),
            (250, 235, 90),
            (90, 220, 120),
            (70, 170, 255),
            (170, 100, 255),
        ],
    ),
    (
        "rare",
        &[
            (70, 140, 255),
            (60, 200, 255),
            (140, 240, 255),
            (80, 160, 255),
            (150, 120, 255),
            (50, 110, 240),
        ],
    ),
    (
        "super",
        &[
            (255, 216, 92),
            (255, 178, 40),
            (255, 242, 175),
            (232, 164, 32),
            (255, 205, 80),
            (214, 144, 24),
        ],
    ),
    (
        "ultra",
        &[
            (255, 40, 110),
            (255, 150, 0),
            (255, 255, 40),
            (40, 255, 110),
            (0, 190, 255),
            (190, 60, 255),
        ],
    ),
];

// UNIMPLEMENTED: function `_miq_pick_card_rarity` has unannotated parameter(s): rng (core/general/miq/miq_cards.py:39:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/miq/miq_cards.py:45:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/miq/miq_cards.py:154:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/miq/miq_cards.py:199:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/miq/miq_cards.py:240:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/miq/miq_cards.py:290:0)

pub const _MIQ_TICKET_PALETTES: (
    (
        i64,
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
    ),
    (
        i64,
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
    ),
    (
        i64,
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
    ),
    (
        i64,
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
    ),
    (
        i64,
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
    ),
    (
        i64,
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
    ),
) = (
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
);

// UNIMPLEMENTED: function `_miq_pick_ticket_palette` has unannotated parameter(s): rng (core/general/miq/miq_cards.py:366:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/miq/miq_cards.py:372:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/miq/miq_cards.py:451:0)

// UNIMPLEMENTED: function `_miq_glass_wrap` has unannotated parameter(s): draw, text, chain, emoji_path (core/general/miq/miq_cards.py:515:0)

// UNIMPLEMENTED: function `_miq_glass_draw_line` has unannotated parameter(s): img, draw, line, chain, emoji_path, fill (core/general/miq/miq_cards.py:537:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/miq/miq_cards.py:557:0)

fn main() {}
