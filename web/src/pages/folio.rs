//! ポートフォリオ枠（/folio/*）の2ページ。
//!
//! 原本: deshihito/BOT web/app/folio/deshihito/page.tsx と
//! app/folio/tadanoen/page.tsx。どちらもサイト共通クロームを持たない
//! 独立ページで、CSS と画像素材は原本の定数を実物転記している
//! （folio/*.css、folio/tadanoen_backdrop.html、folio/tadanoen_assets.rs）。

use std::sync::Arc;

use axum::extract::State;
use axum::response::Response;

use super::{render_page, PageMeta};
use crate::weblib::site::SITE_URL;
use crate::AppState;

#[path = "folio/tadanoen_assets.rs"]
mod tadanoen_assets;

const DESHIHITO_CSS: &str = include_str!("folio/deshihito.css");
const TADANOEN_CSS: &str = include_str!("folio/tadanoen.css");
const TADANOEN_BACKDROP: &str = include_str!("folio/tadanoen_backdrop.html");

/// 原本 folio/deshihito/page.tsx の MOON_ICON。
const MOON_ICON: &str = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 64 64'%3E%3Ccircle cx='32' cy='32' r='30' fill='%23111111'/%3E%3Cpath d='M42 10a24 24 0 1 0 12 32A26 26 0 0 1 42 10z' fill='%23ffffff'/%3E%3C/svg%3E";

fn dh_slot(label: &str) -> String {
    format!("<p class=\"folio-dh-slot\">（{label}：本人が記入）</p>")
}

/// GET /folio/deshihito （原本: app/folio/deshihito/page.tsx）
pub async fn deshihito_page(State(state): State<Arc<AppState>>) -> Response {
    let career = [
        "10代",
        "ハードウェア歴 6年",
        "投資歴 3年",
        "マーケティングの研究を行う",
        "数千人規模のDiscordサーバーの鯖主経験 4回",
        "30000人のユーザーカウントを誇るAGOBOTを運営。",
        "TakasumiBOT サポーター/デベロッパー",
    ]
    .iter()
    .map(|text| format!("<li>{text}</li>"))
    .collect::<String>();
    let body = format!(
        "<div class=\"folio-dh\"><style>{DESHIHITO_CSS}</style>\
<header class=\"folio-dh-header\">deshihito</header>\
<h1>deshihito / lunamOOn</h1><p class=\"folio-dh-alias\">通称：でし</p>{}\
<section><h2>About</h2>{}</section>\
<section><h2>Works</h2>{}</section>\
<section><h2>経歴</h2><ul class=\"folio-dh-career\">{career}</ul></section>\
<section><h2>マリンバ</h2><h3>国際音楽コンクール受賞歴</h3>\
<p>1位：1回</p><p>2位：2回</p><p class=\"sub\">以下入賞省略</p>\
<h3>全国</h3><p>2位：2回</p><p class=\"sub\">以下入賞省略</p></section>\
<section><h2>Skills</h2>{}</section>\
<section><h2>Links</h2>{}</section>\
<footer class=\"folio-dh-footer\">© deshihito</footer></div>",
        dh_slot("キャッチコピー"),
        dh_slot("自己紹介"),
        dh_slot("作品・実績"),
        dh_slot("スキル"),
        dh_slot("リンク"),
    );
    let meta = PageMeta {
        title: Some("deshihito / lunamOOn".to_string()),
        title_full: true,
        canonical: Some("/folio/deshihito".to_string()),
        icon: Some(MOON_ICON.to_string()),
        og_site_name: Some("deshihito".to_string()),
        og_url: Some(format!("{SITE_URL}/folio/deshihito")),
        twitter_card: Some("summary".to_string()),
        omit_og_image: true,
        ..Default::default()
    };
    render_page(&state, "/folio/deshihito", &meta, None, &body)
}

fn fa_slot(label: &str) -> String {
    format!(
        "<div class=\"folio-fa-glass folio-fa-slot\"><span class=\"folio-fa-badge\">差し替え項目</span>\
<div class=\"folio-fa-slotbody\">（{label}：本人が記入）</div></div>"
    )
}

/// 原本 DropMark（size 既定 22）。
fn drop_mark(size: u32) -> String {
    format!(
        "<svg width=\"{size}\" height=\"{size}\" viewBox=\"0 0 64 64\" aria-hidden=\"true\">\
<defs><radialGradient id=\"folio-fa-drop\" cx=\"38%\" cy=\"30%\" r=\"80%\">\
<stop offset=\"0%\" stop-color=\"#a8e6ff\" />\
<stop offset=\"55%\" stop-color=\"#00a2ff\" />\
<stop offset=\"100%\" stop-color=\"#0072e0\" />\
</radialGradient></defs>\
<path d=\"M32 4C32 4 12 30 12 42a20 20 0 1 0 40 0C52 30 32 4 32 4z\" fill=\"url(#folio-fa-drop)\" />\
<ellipse cx=\"24\" cy=\"36\" rx=\"6\" ry=\"9\" fill=\"#ffffff\" opacity=\".55\" /></svg>"
    )
}

/// 原本 H2Icon。
fn h2_icon(d: &str, g: bool) -> String {
    let class = if g {
        "folio-fa-h2icon g"
    } else {
        "folio-fa-h2icon"
    };
    format!(
        "<span class=\"{class}\" aria-hidden=\"true\">\
<svg width=\"16\" height=\"16\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\">\
<path d=\"{d}\" /></svg></span>"
    )
}

/// 原本 BubbleDivider の泡1個分の背景（全サイズ共通）。
const DIVIDER_BUBBLE_BG: &str = "radial-gradient(circle at 34% 23%,rgba(255,255,255,1) 0 6%,rgba(255,255,255,0) 8.5%),radial-gradient(ellipse 60% 34% at 50% 13%,rgba(255,255,255,.95) 0 54%,rgba(255,255,255,.32) 64%,rgba(255,255,255,0) 68%),radial-gradient(ellipse 66% 30% at 50% 112%,rgba(170,255,205,.55) 0 56%,rgba(170,255,205,0) 64%),linear-gradient(180deg,rgba(255,255,255,.10),rgba(255,255,255,.02) 48%,rgba(190,255,215,.30))";
const DIVIDER_BUBBLE_SHADOW: &str = "inset 0 1px 0 rgba(255,255,255,.9),inset 0 0 0 1px rgba(255,255,255,.35),0 1px 2px rgba(0,90,160,.18)";

fn bubble_divider() -> String {
    let mut out = String::from("<div class=\"folio-fa-divider\" aria-hidden=\"true\">");
    for size in [8, 12, 16, 20, 24, 20, 16, 12, 8] {
        out.push_str(&format!(
            "<span style=\"width:{size}px;height:{size}px;border-radius:50%;background:{DIVIDER_BUBBLE_BG};border:1.5px solid rgba(255,255,255,.95);box-shadow:{DIVIDER_BUBBLE_SHADOW}\"></span>"
        ));
    }
    out.push_str("</div>");
    out
}

/// 原本 BUBBLES（42個の決定的生成）。
fn bubbles() -> String {
    let mut out = String::from("<div class=\"folio-fa-bubbles\" aria-hidden=\"true\">");
    for i in 0..42i64 {
        let t = i as f64 / 41.0;
        let x = 2.0 + t * 88.0 + ((i * 37) % 13) as f64 - 6.0;
        let y = 84.0 - t * 72.0 + ((i * 53) % 15) as f64 - 7.0;
        let s = 7 + (i * 29) % 38;
        let o = 0.4 + ((i * 23) % 55) as f64 / 100.0;
        let d = ((i * 17) % 50) as f64 / 10.0;
        let dur = 6.0 + ((i * 11) % 50) as f64 / 10.0;
        out.push_str(&format!(
            "<span class=\"folio-fa-bubble\" style=\"left:{x:.2}%;top:{y:.2}%;width:{s}px;height:{s}px;opacity:{o:.2};animation-delay:{d}s;animation-duration:{dur:.1}s\"></span>"
        ));
    }
    out.push_str("</div>");
    out
}

/// 原本 Aurora。
const AURORA: &str = "<svg class=\"folio-fa-aurora\" viewBox=\"0 0 1440 320\" preserveAspectRatio=\"none\" aria-hidden=\"true\">\
<defs>\
<linearGradient id=\"folio-fa-aurora-a\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"0\">\
<stop offset=\"0%\" stop-color=\"#37f2c8\" /><stop offset=\"52%\" stop-color=\"#7dff8a\" /><stop offset=\"100%\" stop-color=\"#8a7dff\" />\
</linearGradient>\
<linearGradient id=\"folio-fa-aurora-b\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"0\">\
<stop offset=\"0%\" stop-color=\"#4dc9ff\" /><stop offset=\"55%\" stop-color=\"#37f2c8\" /><stop offset=\"100%\" stop-color=\"#c07dff\" />\
</linearGradient></defs>\
<path d=\"M-40 218 C220 96 460 262 740 158 C1020 54 1260 96 1500 176 L1500 66 C1240 150 980 44 700 128 C430 209 210 118 -40 96 Z\" fill=\"url(#folio-fa-aurora-a)\" opacity=\".34\" />\
<path d=\"M-40 268 C260 170 520 300 820 208 C1090 126 1300 168 1500 226 L1500 148 C1270 208 1040 118 780 190 C520 262 260 190 -40 168 Z\" fill=\"url(#folio-fa-aurora-b)\" opacity=\".22\" />\
<path d=\"M-40 196 C240 116 480 226 760 150 C1030 78 1270 112 1500 168 L1500 150 C1260 196 1010 96 740 162 C470 228 220 140 -40 118 Z\" fill=\"#eaffff\" opacity=\".38\" />\
</svg>";

/// 原本 Fish（flip は使われていないため scale(s, s) 固定）。
fn fish(top: &str, left: &str, scale: &str, src: &str) -> String {
    format!(
        "<img class=\"folio-fa-fish\" src=\"{src}\" width=\"78\" height=\"52\" \
style=\"top:{top};left:{left};transform:scale({scale}, {scale})\" alt=\"\" aria-hidden=\"true\" />"
    )
}

/// 原本 FishBubbles（5個のクラスタ固定）。
fn fish_bubbles(top: &str, left: &str) -> String {
    // (x, y, s, opacity, delay)
    let cluster: [(i32, i32, u32, &str, &str); 5] = [
        (0, 0, 7, "0.95", "0"),
        (11, -13, 10, "0.85", "0.7"),
        (24, -27, 6, "0.9", "1.3"),
        (15, -41, 12, "0.75", "0.4"),
        (31, -55, 8, "0.85", "1.8"),
    ];
    let mut out = format!(
        "<div class=\"folio-fa-fishbubbles\" style=\"top:{top};left:{left}\" aria-hidden=\"true\">"
    );
    for (x, y, s, o, d) in cluster {
        out.push_str(&format!(
            "<span class=\"folio-fa-bubble\" style=\"left:{x}px;top:{y}px;width:{s}px;height:{s}px;opacity:{o};animation-delay:{d}s\"></span>"
        ));
    }
    out.push_str("</div>");
    out
}

fn cloud(top: &str, left: &str, scale: &str, delay: &str) -> String {
    format!(
        "<img class=\"folio-fa-cloud\" src=\"{}\" width=\"280\" height=\"120\" \
style=\"top:{top};left:{left};transform:scale({scale});animation-delay:{delay}\" alt=\"\" aria-hidden=\"true\" />",
        tadanoen_assets::CLOUD_SRC
    )
}

fn sparkle(top: &str, left: &str, size: u32, delay: &str) -> String {
    format!(
        "<img class=\"folio-fa-sparkle\" src=\"{}\" width=\"{size}\" height=\"{size}\" \
style=\"top:{top};left:{left};animation-delay:{delay}\" alt=\"\" aria-hidden=\"true\" />",
        tadanoen_assets::SPARKLE_SRC
    )
}

/// GET /folio/tadanoen （原本: app/folio/tadanoen/page.tsx）
pub async fn tadanoen_page(State(state): State<Arc<AppState>>) -> Response {
    let stats = fa_slot("数字").repeat(4);
    let works = fa_slot("作品・実績").repeat(3);
    let links = fa_slot("リンク").repeat(3);
    let career = "<li><div class=\"folio-fa-glass folio-fa-entry\">（経歴：本人が記入）</div></li>"
        .repeat(3);
    let tags = "<span class=\"folio-fa-tag\">（スキル：本人が記入）</span>".repeat(3);
    let decorations = format!(
        "{}{}{}{}\
<span class=\"folio-fa-bokeh\" style=\"width:170px;height:170px;top:9%;right:14%\" aria-hidden=\"true\"></span>\
<span class=\"folio-fa-bokeh\" style=\"width:210px;height:210px;top:34%;left:-60px\" aria-hidden=\"true\"></span>\
<span class=\"folio-fa-bokeh\" style=\"width:130px;height:130px;bottom:16%;right:5%;background:radial-gradient(circle,rgba(190,255,200,.28),rgba(190,255,200,0) 62%)\" aria-hidden=\"true\"></span>\
<span class=\"folio-fa-bokeh\" style=\"width:300px;height:300px;top:46%;left:58%;filter:blur(16px);opacity:0.75\" aria-hidden=\"true\"></span>\
<span class=\"folio-fa-bokeh\" style=\"width:90px;height:90px;top:58%;left:26%;filter:blur(10px);opacity:0.8\" aria-hidden=\"true\"></span>\
{}{}{}\
<img class=\"folio-fa-globe\" src=\"{}\" width=\"148\" height=\"148\" style=\"top:21rem;right:5vw;animation-delay:0.6s\" alt=\"\" aria-hidden=\"true\" />\
{}{}{}\
<div class=\"folio-fa-icon folio-fa-icon-ph\" aria-hidden=\"true\">{}</div>\
{}{}{}{}{}{}",
        bubbles(),
        TADANOEN_BACKDROP,
        "<div class=\"folio-fa-sun\" aria-hidden=\"true\"></div>",
        AURORA,
        cloud("4rem", "4%", "1", "0s"),
        cloud("9.5rem", "52%", "0.7", "2.2s"),
        cloud("2.2rem", "68%", "0.55", "4s"),
        tadanoen_assets::GLOBE_SRC,
        sparkle("12rem", "16%", 22, "0s"),
        sparkle("19rem", "7%", 14, "1.1s"),
        sparkle("26rem", "86%", 16, "0.5s"),
        drop_mark(64),
        fish("11.5rem", "6%", "1", tadanoen_assets::FISH_ORANGE_SRC),
        fish_bubbles("11.9rem", "13.5%"),
        fish("9rem", "31%", "0.9", tadanoen_assets::TANG_SRC),
        fish_bubbles("9.4rem", "38.5%"),
        fish("19.5rem", "24%", "0.85", tadanoen_assets::CLOWN_SRC),
        fish_bubbles("19.9rem", "31.5%"),
    );
    let header = format!(
        "<header class=\"folio-fa-header folio-fa-glass\">{}<span class=\"name\">tadanoen</span></header>",
        drop_mark(22)
    );
    let body = format!(
        "<div class=\"folio-fa\"><style>{TADANOEN_CSS}</style>{decorations}\
<div class=\"folio-fa-inner\">\
{header}\
<div class=\"folio-fa-hero folio-fa-glass\"><h1>tadanoen</h1>{}\
<div class=\"folio-fa-stats\">{stats}</div></div>\
{}\
<section><h2>{}About</h2><div class=\"folio-fa-aboutwrap\">{}</div></section>\
<section><h2>{}Works</h2><div class=\"folio-fa-works\">{works}</div></section>\
<section><h2>{}経歴</h2><ul class=\"folio-fa-career\">{career}</ul></section>\
<section><h2>{}Skills</h2><div class=\"folio-fa-tags\">{tags}</div></section>\
<section><h2>{}Links</h2><div class=\"folio-fa-links\">{links}</div></section>\
<footer class=\"folio-fa-footer folio-fa-glass\">{}<span>© tadanoen</span></footer>\
<p class=\"folio-fa-credits\">写真：リーガルエンゼルフィッシュ Diego Delso（CC BY-SA 4.0）／ カクレクマノミ Nick Hobgood（CC BY-SA 3.0）／ ナンヨウハギ Tewy（CC BY 2.5）— Wikimedia Commons（背景を切り抜いて使用）</p>\
</div></div>",
        fa_slot("キャッチコピー"),
        bubble_divider(),
        h2_icon("M12 21s-7.5-4.6-9.7-9A5.4 5.4 0 0 1 12 6.4 5.4 5.4 0 0 1 21.7 12C19.5 16.4 12 21 12 21z", true),
        fa_slot("自己紹介"),
        h2_icon("M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9L12 3z", false),
        h2_icon("M3 12c2.5 0 2.5 2 5 2s2.5-2 5-2 2.5 2 5 2 2.5-2 3-2M3 18c2.5 0 2.5 2 5 2s2.5-2 5-2 2.5 2 5 2 2.5-2 3-2", true),
        h2_icon("M12 3c2 4.5 6 7.6 6 11a6 6 0 1 1-12 0c0-3.4 4-6.5 6-11z", false),
        h2_icon("M10 14a5 5 0 0 0 7 0l3-3a5 5 0 0 0-7-7l-1.5 1.5M14 10a5 5 0 0 0-7 0l-3 3a5 5 0 0 0 7 7L12.5 19", true),
        drop_mark(15),
    );
    let meta = PageMeta {
        title: Some("tadanoen".to_string()),
        title_full: true,
        canonical: Some("/folio/tadanoen".to_string()),
        icon: Some(tadanoen_assets::DROP_ICON.to_string()),
        og_site_name: Some("tadanoen".to_string()),
        og_url: Some(format!("{SITE_URL}/folio/tadanoen")),
        twitter_card: Some("summary".to_string()),
        omit_og_image: true,
        ..Default::default()
    };
    render_page(&state, "/folio/tadanoen", &meta, None, &body)
}
