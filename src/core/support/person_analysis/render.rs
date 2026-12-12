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

use serde_json::Value;

fn __truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
    }
}
fn __xlate_fmt_f64(__v: f64) -> String {
    if __v.is_nan() {
        return "nan".to_string();
    }
    if __v.is_infinite() {
        return if __v.is_sign_negative() {
            "-inf".to_string()
        } else {
            "inf".to_string()
        };
    }
    if __v == 0.0 {
        return if __v.is_sign_negative() {
            "-0.0".to_string()
        } else {
            "0.0".to_string()
        };
    }
    let __abs = __v.abs();
    if __abs >= 1e16 || __abs < 1e-4 {
        let __raw = format!("{:e}", __v);
        if let Some((__mant, __exp_str)) = __raw.split_once('e') {
            let __exp: i32 = __exp_str.parse().unwrap_or(0);
            let __sign = if __exp < 0 { '-' } else { '+' };
            let __exp_abs = __exp.abs();
            return if __exp_abs < 10 {
                format!("{}e{}0{}", __mant, __sign, __exp_abs)
            } else {
                format!("{}e{}{}", __mant, __sign, __exp_abs)
            };
        }
        return __raw;
    }
    let __s = format!("{}", __v);
    if !__s.contains('.') && !__s.contains('e') {
        format!("{}.0", __s)
    } else {
        __s
    }
}

// from __future__ import annotations (compile-time only)

// import hashlib (mapped)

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

pub fn __data_ACCENT() -> &'static (i64, i64, i64) {
    static DATA: std::sync::OnceLock<(i64, i64, i64)> = std::sync::OnceLock::new();
    DATA.get_or_init(|| DEFAULT_ACCENT)
}

pub const SENT_COLOR: (i64, i64, i64) = (227, 119, 36);

pub const RECEIVED_COLOR: (i64, i64, i64) = (41, 128, 185);

pub const MARGIN: i64 = 28;

pub const HEADER_H: i64 = 132;

pub const TILE_H: i64 = 116;

pub const TILE_GAP: i64 = 16;

pub const SECTION_TITLE_H: i64 = 46;

pub const HISTOGRAM_H: i64 = 168;

pub const PARTNER_ROW_H: i64 = 76;

#[derive(Clone, Debug, PartialEq)]
pub struct PartnerRow {
    pub name: String,
    pub user_id: Option<i64>,
    pub sent: i64,
    pub received: i64,
}
impl std::fmt::Display for PartnerRow {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "PartnerRow(")?;
        write!(
            __f,
            "name='{}'",
            self.name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "user_id={:?}", self.user_id)?;
        write!(__f, ", ")?;
        write!(__f, "sent={}", self.sent)?;
        write!(__f, ", ")?;
        write!(__f, "received={}", self.received)?;
        write!(__f, ")")
    }
}
impl PartnerRow {
    pub fn __xlate_placeholder() -> Self {
        Self {
            name: String::new(),
            user_id: None,
            sent: 0i64,
            received: 0i64,
        }
    }
    pub fn new(name: String, user_id: Option<i64>, sent: i64, received: i64) -> Self {
        Self {
            name,
            user_id,
            sent,
            received,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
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
    pub hours: Vec<i64>,
    pub peaks: Vec<i64>,
    pub partners: Vec<PartnerRow>,
}
impl std::fmt::Display for PersonCard {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "PersonCard(")?;
        write!(
            __f,
            "name='{}'",
            self.name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "username='{}'",
            self.username.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "user_id={:?}", self.user_id)?;
        write!(__f, ", ")?;
        write!(__f, "cluster_label={:?}", self.cluster_label)?;
        write!(__f, ", ")?;
        write!(__f, "cluster_size={}", self.cluster_size)?;
        write!(__f, ", ")?;
        write!(__f, "received={}", self.received)?;
        write!(__f, ", ")?;
        write!(__f, "sent={}", self.sent)?;
        write!(__f, ", ")?;
        write!(__f, "pagerank={}", __xlate_fmt_f64(self.pagerank))?;
        write!(__f, ", ")?;
        write!(__f, "betweenness={:?}", self.betweenness)?;
        write!(__f, ", ")?;
        write!(__f, "hours={:?}", self.hours)?;
        write!(__f, ", ")?;
        write!(__f, "peaks={:?}", self.peaks)?;
        write!(__f, ", ")?;
        write!(__f, "partners={:?}", self.partners)?;
        write!(__f, ")")
    }
}
impl PersonCard {
    pub fn __xlate_placeholder() -> Self {
        Self {
            name: String::new(),
            username: String::new(),
            user_id: None,
            cluster_label: None,
            cluster_size: 0i64,
            received: 0i64,
            sent: 0i64,
            pagerank: 0.0f64,
            betweenness: None,
            hours: Vec::new(),
            peaks: Vec::new(),
            partners: Vec::new(),
        }
    }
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
        hours: Vec<i64>,
        peaks: Vec<i64>,
        partners: Vec<PartnerRow>,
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
            hours,
            peaks,
            partners,
        }
    }
}

// UNIMPLEMENTED: function `_version_of` has unannotated parameter(s): avatars (core/support/person_analysis/render.py:77:0)

pub fn render_person_card_png(card: PersonCard, avatars: Option<Value>) -> Vec<u8> {
    avatars = Some({
        let __v = (avatars).clone();
        if __v.is_some() {
            __v.unwrap()
        } else {
            serde_json::Value::Object(vec![].into_iter().collect())
        }
    });
    let mut key = ("person_analysis".to_string(), _version_of(card, avatars));
    render_cached(key, || _draw_card(card, avatars))
}

// UNIMPLEMENTED: function `_draw_card` has unannotated parameter(s): avatars (core/support/person_analysis/render.py:100:0)

// UNIMPLEMENTED: function `_draw_header` has unannotated parameter(s): draw, img, avatars (core/support/person_analysis/render.py:121:0)

// UNIMPLEMENTED: function `_draw_tiles` has unannotated parameter(s): draw (core/support/person_analysis/render.py:148:0)

// UNIMPLEMENTED: function `_draw_hours` has unannotated parameter(s): draw (core/support/person_analysis/render.py:169:0)

// UNIMPLEMENTED: function `_draw_partners` has unannotated parameter(s): draw, img, avatars (core/support/person_analysis/render.py:212:0)

fn main() {}
