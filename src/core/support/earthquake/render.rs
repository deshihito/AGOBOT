//! 地震情報の投稿文面（Components V2）の組み立て。
//!
//! 文面の組み立て（post_lines）は Discord 非依存の純粋関数にしてあり、
//! EarthquakePostView がそれを TextDisplay 群へ流し込む。最大震度は
//! 震度バッジ画像（badge.py）で大きく見せ、文面側にも必ず震度を書く
//! （画像が読めない環境でも情報が欠けないように）。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/earthquake/render.py:9:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/support/earthquake/render.py:11:0)

// UNIMPLEMENTED: import core.support.earthquake (/home/hatch/workspace/BOT-xlate-src/core/support/earthquake/render.py:13:0)

// UNIMPLEMENTED: import core.support.earthquake (/home/hatch/workspace/BOT-xlate-src/core/support/earthquake/render.py:14:0)

// UNIMPLEMENTED: import core.support.earthquake (/home/hatch/workspace/BOT-xlate-src/core/support/earthquake/render.py:15:0)

// UNIMPLEMENTED: import core.support.earthquake.feed (/home/hatch/workspace/BOT-xlate-src/core/support/earthquake/render.py:16:0)

const AREAS_TEXT_LIMIT: i64 = 2000;

fn _occurred_text(event: QuakeEvent) -> String {
    if event.occurred_at == () {
        return event.key;
    }
    let mut at = event.occurred_at;
    unimplemented!()
}

fn post_lines(event: QuakeEvent) -> Vec<String> {
    "投稿の本文ブロック（Markdown 文字列のリスト）を返す。";
    let mut lines = vec![
        "## 地震情報",
        format!(
            "最大震度 **{}** の地震がありました。",
            feed.scale_label(event.max_scale)
        ),
        format!("発生時刻: {}", _occurred_text(event)),
    ];
    if event.hypocenter_name {
        lines.push(format!("震源: {}", event.hypocenter_name));
    }
    lines.push(format!(
        "規模: {} ／ 深さ: {}",
        feed.format_magnitude(event.magnitude),
        feed.format_depth(event.depth_km)
    ));
    let mut tsunami = feed.tsunami_text(event.domestic_tsunami);
    if tsunami {
        lines.push(tsunami);
    }
    lines
}

fn areas_text(event: QuakeEvent) -> String {
    "震度別の観測地域ブロック。無い場合は空文字。";
    let mut groups = feed.group_points(event.points);
    if !groups {
        return "".to_string();
    }
    let mut parts: Vec<String> = vec![];
    for (scale, names, total) in groups {
        let mut text = format!("**震度{}** ", feed.scale_label(scale)) + &names.join("、");
        let mut rest = total - (names.len() as i64);
        if rest > 0 {
            text += format!(" ほか{}件", rest);
        }
        parts.push(text);
    }
    text = parts.join("\n");
    if (text.len() as i64) > AREAS_TEXT_LIMIT {
        text = format!("{}{}", text[unimplemented!()], "…");
    }
    text
}

// UNIMPLEMENTED: class EarthquakePostView: inheritance from discord.ui.LayoutView is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/earthquake/render.py:66:0)

// UNIMPLEMENTED: function build_post_view: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/earthquake/render.py:104:0)

fn main() {}
