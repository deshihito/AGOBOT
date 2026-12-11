//! 人物分析カードの PIL レンダラ（白基調）。
//!
//! テーマは core/leaderboard_image.py に統一（薄グレーの背景、白カード、
//! 金銀銅ではなく単一アクセント）。レイアウトは参考スクショの構成に寄せる:
//!
//! - ヘッダー: アバター・表示名・@ID・クラスタチップ（C2・51人）
//! - 4タイル: 受け取った／送った／PageRank／媒介中心性（いずれも全期間）
//! - 活発な時間: ピーク時間帯テキスト＋24時間ヒストグラム
//! - よく絡む相手: アバター＋名前＋双方向カウント（→送った／←受けた）
//!
//! 氏名はメンションではなくプレーンテキスト（core/general/user_names.py の
//! 方針）。描画は純関数で、render_cached の LRU で再描画を抑える。

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `hashlib` has no Rust mapping (core/support/person_analysis/render.py:17:0)

// import io (mapped)

// import dataclasses (mapped)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (core/support/person_analysis/render.py:21:0)

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): render_cached (core/support/person_analysis/render.py:23:0)

pub use crate::core::leaderboard_image::BG;
pub use crate::core::leaderboard_image::BOARD_W;
pub use crate::core::leaderboard_image::CARD_BORDER;
pub use crate::core::leaderboard_image::DEFAULT_ACCENT;
pub use crate::core::leaderboard_image::INK;
pub use crate::core::leaderboard_image::MUTE;
// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): board_safe_name, circle_avatar, fit_text, fmt_int (core/support/person_analysis/render.py:24:0)

// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): _card_rect, _darken, _font, _text_w, _tint (core/support/person_analysis/render.py:36:0)

pub const SENT_COLOR: (i64, i64, i64) = (227, 119, 36);

pub const RECEIVED_COLOR: (i64, i64, i64) = (41, 128, 185);

pub const MARGIN: i64 = 28;

pub const HEADER_H: i64 = 132;

pub const TILE_H: i64 = 116;

pub const TILE_GAP: i64 = 16;

pub const SECTION_TITLE_H: i64 = 46;

pub const HISTOGRAM_H: i64 = 168;

pub const PARTNER_ROW_H: i64 = 76;

pub struct PartnerRow {
    pub name: String,
    pub user_id: Option<i64>,
    pub sent: i64,
    pub received: i64,
}
impl PartnerRow {
    pub fn new(name: String, user_id: Option<i64>, sent: i64, received: i64) -> Self {
        Self {
            name,
            user_id,
            sent,
            received,
        }
    }
}

pub struct PersonCard {
    pub name: String,
    pub username: String,
    pub user_id: Option<i64>,
    pub cluster_label: Option<String>,
    pub cluster_size: i64,
    pub received: i64,
    pub sent: i64,
    pub pagerank: f64,
    pub betweenness: Option<f64>,
}
impl PersonCard {
    pub fn new(
        name: String,
        username: String,
        user_id: Option<i64>,
        cluster_label: Option<String>,
        cluster_size: i64,
        received: i64,
        sent: i64,
        pagerank: f64,
        betweenness: Option<f64>,
    ) -> Self {
        Self {
            name,
            username,
            user_id,
            cluster_label,
            cluster_size,
            received,
            sent,
            pagerank,
            betweenness,
        }
    }
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/support/person_analysis/render.py:72:4)
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/support/person_analysis/render.py:73:4)
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/support/person_analysis/render.py:74:4)
}

// UNIMPLEMENTED: function `_version_of` has unannotated parameter(s): avatars (core/support/person_analysis/render.py:77:0)

// UNIMPLEMENTED: function `render_person_card_png` has unannotated parameter(s): avatars (core/support/person_analysis/render.py:92:0)

// UNIMPLEMENTED: function `_draw_card` has unannotated parameter(s): avatars (core/support/person_analysis/render.py:100:0)

// UNIMPLEMENTED: function `_draw_header` has unannotated parameter(s): draw, img, avatars (core/support/person_analysis/render.py:121:0)

// UNIMPLEMENTED: function `_draw_tiles` has unannotated parameter(s): draw (core/support/person_analysis/render.py:148:0)

// UNIMPLEMENTED: function `_draw_hours` has unannotated parameter(s): draw (core/support/person_analysis/render.py:169:0)

// UNIMPLEMENTED: function `_draw_partners` has unannotated parameter(s): draw, img, avatars (core/support/person_analysis/render.py:212:0)

pub fn main() {
    let mut ACCENT = DEFAULT_ACCENT;
}
