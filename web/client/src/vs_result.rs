//! 診断結果の表示（原本: web/app/viewslopper/ResultView.tsx）と
//! 16:9 カード画像の描画（web/lib/viewslopper/viewslopper-card.ts）。
//! 診断画面と履歴画面で共有する。

use js_sys::Date;
use serde_json::Value;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use crate::util::{document, esc_html};
use crate::vs_core::{
    appearance_verdict_for, card_verdict, score_color, ux_verdict_for, verdict_for,
};

pub const CARD_WIDTH: f64 = 1280.0;
pub const CARD_HEIGHT: f64 = 720.0;
const FONT: &str = "system-ui, -apple-system, \"Hiragino Sans\", \"Noto Sans JP\", sans-serif";

fn num(v: &Value, key: &str) -> i64 {
    v.get(key).and_then(|x| x.as_i64()).unwrap_or(0)
}

fn text(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string()
}

fn severity_label(severity: &str) -> &'static str {
    match severity {
        "high" => "致命傷",
        "mid" => "痛い",
        _ => "小傷",
    }
}

fn severity_color(severity: &str) -> &'static str {
    match severity {
        "high" => "#e5484d",
        "mid" => "#e5b83b",
        _ => "#8a8f98",
    }
}

fn findings_html(findings: &[Value]) -> String {
    let mut out = String::from("<div style=\"display:grid;gap:12px;margin-top:14px\">");
    for f in findings {
        let severity = text(f, "severity");
        let color = severity_color(&severity);
        out.push_str(&format!(
            "<article style=\"border:1px solid #23252a;border-radius:12px;padding:14px 16px;background:#121316\">\
<p style=\"margin:0;font-weight:700\">\
<span style=\"color:{color};font-size:12px;border:1px solid {color};border-radius:999px;padding:2px 8px;margin-right:8px\">{}</span>{}</p>\
<p style=\"margin:8px 0 0;color:#d6d9de\">{}</p>\
<p style=\"margin:6px 0;line-height:1.7\">{}</p>\
<p style=\"margin:0;color:#b6bac2;line-height:1.7\">せめて直せ: {}</p></article>",
            severity_label(&severity),
            esc_html(&text(f, "axis")),
            esc_html(&text(f, "evidence")),
            esc_html(&text(f, "why")),
            esc_html(&text(f, "fix")),
        ));
    }
    out.push_str("</div>");
    out
}

/// ResultView の HTML。scope はカード生成ボタンの識別子
/// （診断画面は "main"、履歴は "h<savedAt>"）。
pub fn result_view_html(result: &Value, scope: &str) -> String {
    let score = num(result, "score");
    let color = score_color(score);
    let url = text(result, "url");
    let title = text(result, "title");
    let mut out = String::from("<section aria-label=\"診断結果\" style=\"margin-top:28px\">");
    out.push_str(&format!(
        "<div style=\"display:flex;align-items:baseline;gap:14px;flex-wrap:wrap\">\
<span style=\"font-size:56px;font-weight:800;color:{color};line-height:1\">{score}</span>\
<span style=\"font-size:18px;font-weight:700\">{}</span>\
<span style=\"color:#8a8f98;font-size:13px\">Slop Score</span></div>\
<p style=\"font-size:20px;font-weight:800;color:{color};margin:12px 0 0;line-height:1.5\">{}</p>\
<p style=\"color:#b6bac2;margin:8px 0 0;line-height:1.6\">{}</p>",
        esc_html(&text(result, "grade")),
        verdict_for(score),
        esc_html(if title.is_empty() { &url } else { &title }),
    ));
    // 次元バー。
    out.push_str("<div style=\"margin-top:20px;display:grid;gap:10px\">");
    if let Some(dims) = result.get("dimensions").and_then(|v| v.as_array()) {
        for d in dims {
            let dscore = num(d, "score");
            out.push_str(&format!(
                "<div style=\"display:grid;grid-template-columns:130px 1fr 36px;align-items:center;gap:10px\">\
<span style=\"font-size:13px;color:#d6d9de\">{}</span>\
<span style=\"height:10px;border-radius:5px;background:#23252a;overflow:hidden\">\
<span style=\"display:block;height:100%;width:{dscore}%;background:{}\"></span></span>\
<span style=\"text-align:right;font-variant-numeric:tabular-nums\">{dscore}</span></div>",
                esc_html(&text(d, "label")),
                score_color(dscore),
            ));
        }
    }
    out.push_str("</div>");
    // 言い渡し。
    out.push_str("<h2 style=\"font-size:18px;margin:28px 0 12px\">言い渡し</h2><div style=\"display:grid;gap:12px\">");
    if let Some(items) = result.get("diagnosis").and_then(|v| v.as_array()) {
        for item in items {
            let evidence = text(item, "evidence");
            let evidence_html = if evidence.is_empty() {
                String::new()
            } else {
                format!(
                    "<blockquote style=\"margin:8px 0;padding:8px 12px;border-left:3px solid #e5484d;background:#17191c;color:#d6d9de;line-height:1.6\">{}</blockquote>",
                    esc_html(&evidence)
                )
            };
            out.push_str(&format!(
                "<article style=\"border:1px solid #23252a;border-radius:12px;padding:14px 16px;background:#121316\">\
<p style=\"margin:0;font-weight:700\">{}</p>{evidence_html}\
<p style=\"margin:6px 0;line-height:1.7\">{}</p>\
<p style=\"margin:0;color:#b6bac2;line-height:1.7\">せめて直せ: {}</p></article>",
                esc_html(&text(item, "label")),
                esc_html(&text(item, "why")),
                esc_html(&text(item, "fix")),
            ));
        }
    }
    out.push_str("</div>");
    let source_text = if text(result, "scoreSource") == "llm" {
        "AIが容赦なく採点"
    } else {
        "ルールで容赦なく採点"
    };
    let rendered = if result
        .get("rendered")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        " ・ 描画経由"
    } else {
        ""
    };
    out.push_str(&format!(
        "<p style=\"color:#6d7278;font-size:12px;margin-top:14px\">{source_text}{rendered}</p>"
    ));
    // UX。
    let ux = result.get("ux").cloned().unwrap_or(Value::Null);
    let friction = num(&ux, "friction");
    out.push_str(&format!(
        "<h2 style=\"font-size:18px;margin:32px 0 12px\">UX・配置（迷子製造チェック）</h2>\
<div style=\"display:flex;align-items:baseline;gap:14px;flex-wrap:wrap\">\
<span style=\"font-size:40px;font-weight:800;color:{};line-height:1\">{friction}</span>\
<span style=\"font-size:16px;font-weight:700\">{}</span></div>\
<p style=\"font-size:16px;font-weight:700;color:{};margin:10px 0 0\">{}</p>",
        score_color(friction),
        esc_html(&text(&ux, "grade")),
        score_color(friction),
        ux_verdict_for(friction),
    ));
    let ux_findings = ux
        .get("findings")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if ux_findings.is_empty() {
        out.push_str(
            "<p style=\"color:#b6bac2;margin-top:12px\">目立った摩擦はなし。文句のつけようがない。珍しい。</p>",
        );
    } else {
        out.push_str(&findings_html(&ux_findings));
    }
    // 外観。
    out.push_str("<h2 style=\"font-size:18px;margin:32px 0 12px\">外観（その量産顔）</h2>");
    match result.get("appearance") {
        Some(appearance) if !appearance.is_null() => {
            let ascore = num(appearance, "score");
            out.push_str(&format!(
                "<div style=\"display:flex;align-items:baseline;gap:14px;flex-wrap:wrap\">\
<span style=\"font-size:40px;font-weight:800;color:{};line-height:1\">{ascore}</span>\
<span style=\"font-size:16px;font-weight:700\">{}</span>\
<span style=\"color:#8a8f98;font-size:13px\">外観スコア</span></div>\
<p style=\"font-size:16px;font-weight:700;color:{};margin:10px 0 0\">{}</p>",
                score_color(ascore),
                esc_html(&text(appearance, "grade")),
                score_color(ascore),
                appearance_verdict_for(ascore),
            ));
            let screenshot = text(appearance, "screenshotUrl");
            out.push_str(&format!(
                "<img src=\"{}\" alt=\"採点に使ったページのスクリーンショット\" style=\"width:100%;border-radius:12px;border:1px solid #23252a;margin-top:14px\">",
                esc_html(&screenshot)
            ));
            let a_findings = appearance
                .get("findings")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            if a_findings.is_empty() {
                out.push_str(
                    "<p style=\"color:#b6bac2;margin-top:12px\">目立った問題はなし。見た目だけは人間やってる。</p>",
                );
            } else {
                out.push_str(&findings_html(&a_findings));
            }
        }
        _ => {
            out.push_str(
                "<p style=\"color:#b6bac2\">外観は採点できなかった。顔を見せないページは、それはそれで怪しい。</p>",
            );
        }
    }
    // カード生成。
    out.push_str(&format!(
        "<div style=\"margin-top:32px;border-top:1px solid #23252a;padding-top:20px\">\
<button type=\"button\" data-act=\"card\" data-scope=\"{scope}\" \
style=\"padding:12px 20px;border-radius:10px;border:none;font-weight:700;font-size:15px;background:#f2f3f5;color:#17191c;cursor:pointer\">\
晒し上げカードを作る（16:9）</button>\
<span data-card-preview=\"{scope}\" style=\"display:contents\"></span></div></section>"
    ));
    out
}

/// カード生成後のプレビュー（原本 ResultView の cardUrl 表示）。
pub fn card_preview_html(data_url: &str, file_name: &str) -> String {
    format!(
        "<div style=\"margin-top:16px\">\
<img src=\"{}\" alt=\"診断結果の16:9カード画像\" style=\"width:100%;border-radius:12px;border:1px solid #23252a\">\
<p style=\"margin-top:10px;font-size:13px\">\
<a href=\"{}\" download=\"{}\" style=\"color:#d6d9de\">証拠画像を保存する</a>\
<span style=\"color:#6d7278\">（長押しでも保存できます）</span></p></div>",
        esc_html(data_url),
        esc_html(data_url),
        esc_html(file_name)
    )
}

// ------------------------------------------------------------
// カード描画（viewslopper-card.ts）
// ------------------------------------------------------------

fn round_rect(ctx: &CanvasRenderingContext2d, x: f64, y: f64, w: f64, h: f64, r: f64) {
    ctx.begin_path();
    ctx.move_to(x + r, y);
    let _ = ctx.arc_to(x + w, y, x + w, y + h, r);
    let _ = ctx.arc_to(x + w, y + h, x, y + h, r);
    let _ = ctx.arc_to(x, y + h, x, y, r);
    let _ = ctx.arc_to(x, y, x + w, y, r);
    ctx.close_path();
}

fn measure(ctx: &CanvasRenderingContext2d, text: &str) -> f64 {
    ctx.measure_text(text).map(|m| m.width()).unwrap_or(0.0)
}

fn fit_text(ctx: &CanvasRenderingContext2d, text: &str, max_width: f64) -> String {
    if measure(ctx, text) <= max_width {
        return text.to_string();
    }
    let mut t: Vec<char> = text.chars().collect();
    loop {
        if t.is_empty() {
            return "…".to_string();
        }
        let candidate: String = t.iter().collect::<String>() + "…";
        if measure(ctx, &candidate) <= max_width {
            return candidate;
        }
        t.pop();
    }
}

fn wrap_text(
    ctx: &CanvasRenderingContext2d,
    text: &str,
    max_width: f64,
    max_lines: usize,
) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut rest: Vec<char> = text.chars().collect();
    while !rest.is_empty() && lines.len() < max_lines {
        let rest_str: String = rest.iter().collect();
        let mut end = rest.len();
        while end > 0 {
            let slice: String = rest[..end].iter().collect();
            if measure(ctx, &slice) <= max_width {
                break;
            }
            end -= 1;
        }
        if end == 0 {
            end = 1;
        }
        if end < rest.len() {
            lines.push(rest[..end].iter().collect());
            rest = rest[end..].to_vec();
        } else {
            lines.push(rest_str);
            rest.clear();
        }
    }
    if !rest.is_empty() && !lines.is_empty() {
        let last = lines.last().expect("line").clone() + &rest.iter().collect::<String>();
        let fitted = fit_text(ctx, &last, max_width);
        *lines.last_mut().expect("line") = fitted;
    }
    lines
}

/// 16:9 カードを canvas に描く（原本 drawScoreCard）。
/// saved_at は診断日（ミリ秒）。None は今日。
pub fn draw_score_card(canvas: &HtmlCanvasElement, result: &Value, saved_at: Option<f64>) {
    canvas.set_width(CARD_WIDTH as u32);
    canvas.set_height(CARD_HEIGHT as u32);
    let Some(ctx) = canvas
        .get_context("2d")
        .ok()
        .flatten()
        .and_then(|v| v.dyn_into::<CanvasRenderingContext2d>().ok())
    else {
        return;
    };
    let score = num(result, "score");
    let url = text(result, "url");
    let title = text(result, "title");

    ctx.set_fill_style_str("#0e0f11");
    ctx.fill_rect(0.0, 0.0, CARD_WIDTH, CARD_HEIGHT);
    ctx.set_stroke_style_str("#23252a");
    ctx.set_line_width(2.0);
    round_rect(
        &ctx,
        24.0,
        24.0,
        CARD_WIDTH - 48.0,
        CARD_HEIGHT - 48.0,
        24.0,
    );
    ctx.stroke();

    // ヘッダー。
    ctx.set_fill_style_str("#f2f3f5");
    ctx.set_font(&format!("700 30px {FONT}"));
    let _ = ctx.fill_text("viewslopper", 56.0, 86.0);
    ctx.set_fill_style_str("#8a8f98");
    ctx.set_font(&format!("22px {FONT}"));
    let date = match saved_at {
        Some(ms) => Date::new(&wasm_bindgen::JsValue::from_f64(ms)),
        None => Date::new_0(),
    };
    let date_text = format!(
        "{}/{:02}/{:02}",
        date.get_full_year(),
        date.get_month() + 1,
        date.get_date()
    );
    let _ = ctx.fill_text(
        &date_text,
        CARD_WIDTH - 56.0 - measure(&ctx, &date_text),
        86.0,
    );
    ctx.set_stroke_style_str("#23252a");
    ctx.begin_path();
    ctx.move_to(56.0, 112.0);
    ctx.line_to(CARD_WIDTH - 56.0, 112.0);
    ctx.stroke();

    // 左: スコア本体。
    ctx.set_fill_style_str("#8a8f98");
    ctx.set_font(&format!("600 20px {FONT}"));
    let _ = ctx.fill_text("SLOP SCORE", 56.0, 168.0);
    ctx.set_fill_style_str(score_color(score));
    ctx.set_font(&format!("800 190px {FONT}"));
    let _ = ctx.fill_text(&score.to_string(), 52.0, 348.0);
    ctx.set_fill_style_str("#f2f3f5");
    ctx.set_font(&format!("700 44px {FONT}"));
    let _ = ctx.fill_text(&text(result, "grade"), 56.0, 416.0);

    // 一言判決。
    ctx.set_fill_style_str(score_color(score));
    ctx.set_font(&format!("700 27px {FONT}"));
    let _ = ctx.fill_text(&fit_text(&ctx, card_verdict(score), 520.0), 56.0, 462.0);

    // タイトルと URL。
    ctx.set_fill_style_str("#d6d9de");
    ctx.set_font(&format!("30px {FONT}"));
    let title_text = if title.is_empty() { &url } else { &title };
    let title_lines = wrap_text(&ctx, title_text, 500.0, 2);
    for (i, line) in title_lines.iter().enumerate() {
        let _ = ctx.fill_text(line, 56.0, 516.0 + i as f64 * 42.0);
    }
    ctx.set_fill_style_str("#8a8f98");
    ctx.set_font(&format!("22px {FONT}"));
    let _ = ctx.fill_text(
        &fit_text(&ctx, &url, 500.0),
        56.0,
        516.0 + title_lines.len() as f64 * 42.0 + 8.0,
    );

    // 左下: サブスコア。
    let mut stats: Vec<String> = Vec::new();
    if let Some(friction) = result
        .get("ux")
        .and_then(|ux| ux.get("friction"))
        .and_then(|v| v.as_i64())
    {
        stats.push(format!("UX {friction}"));
    }
    if let Some(ascore) = result
        .get("appearance")
        .and_then(|a| a.get("score"))
        .and_then(|v| v.as_i64())
    {
        stats.push(format!("外観 {ascore}"));
    }
    if !stats.is_empty() {
        ctx.set_fill_style_str("#b6bac2");
        ctx.set_font(&format!("600 26px {FONT}"));
        let _ = ctx.fill_text(&stats.join("　　"), 56.0, 648.0);
    }

    // 右: 次元の内訳バー。
    ctx.set_fill_style_str("#8a8f98");
    ctx.set_font(&format!("600 20px {FONT}"));
    let _ = ctx.fill_text("内訳（言い逃れ不可）", 640.0, 168.0);
    let bar_x = 820.0;
    let bar_w = 300.0;
    if let Some(dims) = result.get("dimensions").and_then(|v| v.as_array()) {
        for (i, d) in dims.iter().take(6).enumerate() {
            let y = 196.0 + i as f64 * 68.0;
            let dscore = num(d, "score");
            ctx.set_fill_style_str("#d6d9de");
            ctx.set_font(&format!("24px {FONT}"));
            let _ = ctx.fill_text(&fit_text(&ctx, &text(d, "label"), 168.0), 640.0, y + 22.0);
            ctx.set_fill_style_str("#23252a");
            round_rect(&ctx, bar_x, y + 6.0, bar_w, 16.0, 8.0);
            ctx.fill();
            if dscore > 0 {
                ctx.set_fill_style_str(score_color(dscore));
                round_rect(
                    &ctx,
                    bar_x,
                    y + 6.0,
                    (bar_w * dscore as f64 / 100.0).max(16.0),
                    16.0,
                    8.0,
                );
                ctx.fill();
            }
            ctx.set_fill_style_str("#f2f3f5");
            ctx.set_font(&format!("700 26px {FONT}"));
            let v = dscore.to_string();
            let _ = ctx.fill_text(&v, CARD_WIDTH - 56.0 - measure(&ctx, &v), y + 24.0);
        }
    }

    // フッター。
    ctx.set_fill_style_str("#6d7278");
    ctx.set_font(&format!("20px {FONT}"));
    let foot = "viewslopper.agobot.app";
    let _ = ctx.fill_text(foot, CARD_WIDTH - 56.0 - measure(&ctx, foot), 676.0);
}

/// カード生成の実行（canvas を作って描き、dataURL とファイル名を返す）。
pub fn make_card(result: &Value, saved_at: Option<f64>) -> Option<(String, String)> {
    let canvas: HtmlCanvasElement = document().create_element("canvas").ok()?.dyn_into().ok()?;
    draw_score_card(&canvas, result, saved_at);
    let data_url = canvas.to_data_url_with_type("image/png").ok()?;
    let score = num(result, "score");
    let host = web_sys::Url::new(&text(result, "url"))
        .ok()
        .map(|u| u.hostname());
    let name = crate::vs_core::build_card_file_name(host.as_deref(), score);
    Some((data_url, name))
}
