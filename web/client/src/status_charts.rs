//! ステータスの対話チャート（原本: web/app/status/StatusCharts.tsx）。
//!
//! サーバーが SVG とデータ（JSON）を描画し、ここがクリック選択
//! （最も近い点／バー／稼働率バーとポップアップ）を担う。寸法・色・
//! ポップアップ位置の計算は原本の式そのまま。

use std::cell::Cell;
use std::rc::Rc;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{Element, MouseEvent};

use crate::util::{document, fmt_fixed1, fmt_num, query, query_all, script_json};

const WIDTH: f64 = 560.0;
const HEIGHT: f64 = 140.0;
const PAD: f64 = 8.0;

#[derive(Debug, Clone)]
pub struct Point {
    pub label: String,
    pub value: i64,
}

fn parse_points(wrap: &Element) -> Vec<Point> {
    let Some(script) = query(wrap, "script.chart-points") else {
        return Vec::new();
    };
    let Some(data) = script_json(&script) else {
        return Vec::new();
    };
    data.as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    Some(Point {
                        label: item.get("label")?.as_str()?.to_string(),
                        value: item.get("value")?.as_i64()?,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// 原本 clampPct。
fn clamp_pct(pct: f64, lo: f64, hi: f64) -> f64 {
    pct.min(hi).max(lo)
}

/// JS の数値→文字列（% 位置指定用。Rust の Display は最短往復表現で JS と揃う）。
fn js_num(value: f64) -> String {
    if value == value.trunc() && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

/// 系列グラフの座標計算（原本 InteractiveSeriesChart）。
pub fn series_coords(points: &[Point]) -> Vec<(f64, f64)> {
    let max = points.iter().map(|p| p.value).max().unwrap_or(0) as f64;
    let min = points.iter().map(|p| p.value).min().unwrap_or(0) as f64;
    let range = if max - min == 0.0 { 1.0 } else { max - min };
    let step_x = step_x(points.len());
    points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            (
                PAD + i as f64 * step_x,
                HEIGHT - PAD - (p.value as f64 - min) / range * (HEIGHT - PAD * 2.0),
            )
        })
        .collect()
}

fn step_x(count: usize) -> f64 {
    if count > 1 {
        (WIDTH - PAD * 2.0) / (count - 1) as f64
    } else {
        0.0
    }
}

/// クリック位置 → 最も近い点の添字（原本 onClick）。
pub fn series_index_at(view_x: f64, count: usize) -> usize {
    let step = step_x(count);
    let step = if step == 0.0 { 1.0 } else { step };
    let index = ((view_x - PAD) / step).round() as i64;
    index.clamp(0, count.saturating_sub(1) as i64) as usize
}

/// 時間帯グラフのクリック位置 → バーの添字（原本 onClick）。
pub fn hours_index_at(ratio: f64, count: usize) -> usize {
    let index = (ratio * count as f64).floor() as i64;
    index.clamp(0, count.saturating_sub(1) as i64) as usize
}

fn clear_popup(wrap: &Element) {
    for pop in query_all(wrap, ".chart-pop") {
        pop.remove();
    }
}

fn show_popup(wrap: &Element, left_pct: f64, top_pct: f64, label: &str, strong_html: &str) {
    clear_popup(wrap);
    let Ok(div) = document().create_element("div") else {
        return;
    };
    div.set_class_name("chart-pop");
    if let Ok(html) = div.clone().dyn_into::<web_sys::HtmlElement>() {
        let _ = html
            .style()
            .set_property("left", &format!("{}%", js_num(left_pct)));
        let _ = html
            .style()
            .set_property("top", &format!("{}%", js_num(top_pct)));
    }
    div.set_inner_html(&format!(
        "<span class=\"chart-pop-label\">{}</span><strong>{}</strong>",
        crate::util::esc_html(label),
        strong_html
    ));
    let _ = wrap.append_child(&div);
}

fn svg_element(tag: &str) -> Option<Element> {
    document()
        .create_element_ns(Some("http://www.w3.org/2000/svg"), tag)
        .ok()
}

fn init_series(wrap: Element) {
    let points = parse_points(&wrap);
    if points.len() < 2 {
        return;
    }
    let Some(svg) = query(&wrap, "svg") else {
        return;
    };
    let color = wrap
        .get_attribute("data-color")
        .unwrap_or_else(|| "#2f9e44".to_string());
    let coords = series_coords(&points);
    let selected: Rc<Cell<Option<usize>>> = Rc::new(Cell::new(None));

    let wrap_ref = wrap.clone();
    let svg_ref = svg.clone();
    let on_click = Closure::wrap(Box::new(move |event: MouseEvent| {
        let rect = svg_ref.get_bounding_client_rect();
        let view_x = (event.client_x() as f64 - rect.left()) / rect.width() * WIDTH;
        let index = series_index_at(view_x, points.len());
        let next = if selected.get() == Some(index) {
            None
        } else {
            Some(index)
        };
        selected.set(next);

        // 既存の選択マーカーを消してから引き直す。
        for marker in query_all(&svg_ref, ".chart-selection") {
            marker.remove();
        }
        clear_popup(&wrap_ref);
        let Some(index) = next else {
            return;
        };
        let (x, y) = coords[index];
        if let Some(line) = svg_element("line") {
            line.set_attribute("class", "chart-selection").ok();
            line.set_attribute("x1", &js_num(x)).ok();
            line.set_attribute("y1", &js_num(PAD)).ok();
            line.set_attribute("x2", &js_num(x)).ok();
            line.set_attribute("y2", &js_num(HEIGHT - PAD)).ok();
            line.set_attribute("stroke", &color).ok();
            line.set_attribute("stroke-width", "1").ok();
            line.set_attribute("stroke-dasharray", "3 3").ok();
            line.set_attribute("opacity", "0.55").ok();
            let _ = svg_ref.append_child(&line);
        }
        if let Some(circle) = svg_element("circle") {
            circle.set_attribute("class", "chart-selection").ok();
            circle.set_attribute("cx", &js_num(x)).ok();
            circle.set_attribute("cy", &js_num(y)).ok();
            circle.set_attribute("r", "5").ok();
            circle.set_attribute("fill", "#ffffff").ok();
            circle.set_attribute("stroke", &color).ok();
            circle.set_attribute("stroke-width", "2.5").ok();
            let _ = svg_ref.append_child(&circle);
        }
        let point = &points[index];
        show_popup(
            &wrap_ref,
            clamp_pct(x / WIDTH * 100.0, 13.0, 87.0),
            y / HEIGHT * 100.0,
            &point.label.replace('-', "/"),
            &crate::util::esc_html(&fmt_num(point.value)),
        );
    }) as Box<dyn FnMut(MouseEvent)>);
    let _ = svg.add_event_listener_with_callback("click", on_click.as_ref().unchecked_ref());
    on_click.forget();
}

fn init_hours(wrap: Element) {
    let points = parse_points(&wrap);
    if points.is_empty() {
        return;
    }
    let Some(svg) = query(&wrap, "svg") else {
        return;
    };
    let rects = query_all(&svg, "rect");
    if rects.len() != points.len() {
        return;
    }
    let max = points.iter().map(|p| p.value).max().unwrap_or(0).max(1) as f64;
    let selected: Rc<Cell<Option<usize>>> = Rc::new(Cell::new(None));

    let wrap_ref = wrap.clone();
    let on_click = Closure::wrap(Box::new(move |event: MouseEvent| {
        let rect = event
            .current_target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .map(|el| el.get_bounding_client_rect());
        let Some(rect) = rect else {
            return;
        };
        let ratio = (event.client_x() as f64 - rect.left()) / rect.width();
        let index = hours_index_at(ratio, points.len());
        let next = if selected.get() == Some(index) {
            None
        } else {
            Some(index)
        };
        selected.set(next);

        for (i, bar) in rects.iter().enumerate() {
            if Some(i) == next {
                bar.set_attribute("fill", "#1f7a33").ok();
                bar.set_attribute("stroke", "#0d3a56").ok();
                bar.set_attribute("stroke-width", "1.2").ok();
            } else {
                bar.set_attribute("fill", "#2f9e44").ok();
                bar.set_attribute("stroke", "none").ok();
                bar.set_attribute("stroke-width", "0").ok();
            }
        }
        clear_popup(&wrap_ref);
        let Some(index) = next else {
            return;
        };
        let point = &points[index];
        let bar_height = (point.value as f64 / max * (HEIGHT - 16.0)).max(1.0);
        // 原本: label.replace("-", "/") は最初の1つだけ置換する。
        let label = point.label.replacen('-', "/", 1);
        show_popup(
            &wrap_ref,
            clamp_pct(
                (index as f64 + 0.5) / points.len() as f64 * 100.0,
                13.0,
                87.0,
            ),
            (HEIGHT - bar_height) / HEIGHT * 100.0,
            &label,
            &crate::util::esc_html(&format!("{} 回", fmt_num(point.value))),
        );
    }) as Box<dyn FnMut(MouseEvent)>);
    let _ = svg.add_event_listener_with_callback("click", on_click.as_ref().unchecked_ref());
    on_click.forget();
}

#[derive(Debug, Clone)]
struct UptimeItem {
    date: String,
    ratio: Option<f64>,
    samples: Option<i64>,
    expected: i64,
}

fn init_uptime(wrap: Element) {
    let Some(script) = query(&wrap, "script.uptime-data") else {
        return;
    };
    let Some(data) = script_json(&script) else {
        return;
    };
    let items: Vec<UptimeItem> = data
        .get("items")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    Some(UptimeItem {
                        date: item.get("date")?.as_str()?.to_string(),
                        ratio: item.get("ratio").and_then(|v| v.as_f64()),
                        samples: item.get("samples").and_then(|v| v.as_i64()),
                        expected: item.get("expected").and_then(|v| v.as_i64()).unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    if items.is_empty() {
        return;
    }
    let pct = data.get("pct").and_then(|v| v.as_f64());
    let recorded_days = data
        .get("recordedDays")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let bars_wrap = query(&wrap, ".uptime-bars");
    let Some(bars_wrap) = bars_wrap else {
        return;
    };
    let bars = query_all(&bars_wrap, ".uptime-bar");
    let pct_button = query(&wrap, ".uptime-pct");

    // 選択状態: None / Bar(i) / Summary。
    #[derive(Clone, Copy, PartialEq)]
    enum Sel {
        None,
        Bar(usize),
        Summary,
    }
    let selected: Rc<Cell<Sel>> = Rc::new(Cell::new(Sel::None));

    let render = {
        let wrap = wrap.clone();
        let bars = bars.clone();
        let items = items.clone();
        move |sel: Sel| {
            for (i, bar) in bars.iter().enumerate() {
                if sel == Sel::Bar(i) {
                    bar.class_list().add_1("sel").ok();
                } else {
                    bar.class_list().remove_1("sel").ok();
                }
            }
            clear_popup(&wrap);
            match sel {
                Sel::None => {}
                Sel::Bar(i) => {
                    let item = &items[i];
                    let strong = match item.ratio {
                        None => "記録なし".to_string(),
                        Some(ratio) => {
                            let mut html = format!("稼働率 {}%", fmt_fixed1(ratio * 100.0));
                            if let Some(samples) = item.samples {
                                html.push_str(&format!(
                                    "<span class=\"chart-pop-sub\">記録 {}/{}</span>",
                                    samples, item.expected
                                ));
                            }
                            html
                        }
                    };
                    show_popup(
                        &wrap,
                        clamp_pct((i as f64 + 0.5) / items.len() as f64 * 100.0, 16.0, 84.0),
                        0.0,
                        &item.date.replace('-', "/"),
                        &strong,
                    );
                }
                Sel::Summary => {
                    let strong = match pct {
                        None => {
                            format!(
                                "—<span class=\"chart-pop-sub\">記録のある日 {}/{}日</span>",
                                recorded_days,
                                items.len()
                            )
                        }
                        Some(pct) => format!(
                            "稼働率 {}%<span class=\"chart-pop-sub\">記録のある日 {}/{}日</span>",
                            fmt_fixed1(pct),
                            recorded_days,
                            items.len()
                        ),
                    };
                    show_popup(&wrap, 50.0, 0.0, "過去30日の平均", &strong);
                }
            }
        }
    };
    let render = Rc::new(render);

    for (i, bar) in bars.iter().enumerate() {
        let selected = selected.clone();
        let render = render.clone();
        let on_click = Closure::wrap(Box::new(move |_event: web_sys::Event| {
            let next = if selected.get() == Sel::Bar(i) {
                Sel::None
            } else {
                Sel::Bar(i)
            };
            selected.set(next);
            render(next);
        }) as Box<dyn FnMut(web_sys::Event)>);
        let _ = bar.add_event_listener_with_callback("click", on_click.as_ref().unchecked_ref());
        on_click.forget();
    }
    if let Some(button) = pct_button {
        let selected = selected.clone();
        let render = render.clone();
        let on_click = Closure::wrap(Box::new(move |_event: web_sys::Event| {
            let next = if selected.get() == Sel::Summary {
                Sel::None
            } else {
                Sel::Summary
            };
            selected.set(next);
            render(next);
        }) as Box<dyn FnMut(web_sys::Event)>);
        let _ = button.add_event_listener_with_callback("click", on_click.as_ref().unchecked_ref());
        on_click.forget();
    }
}

pub fn init() {
    for wrap in crate::util::query_all_doc(".chart-wrap") {
        match wrap.get_attribute("data-chart").as_deref() {
            Some("series") => init_series(wrap),
            Some("hours") => init_hours(wrap),
            Some("uptime") => init_uptime(wrap),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(values: &[i64]) -> Vec<Point> {
        values
            .iter()
            .map(|v| Point {
                label: "2026-12-01".to_string(),
                value: *v,
            })
            .collect()
    }

    #[test]
    fn series_coords_normalize() {
        let coords = series_coords(&points(&[0, 50, 100]));
        assert_eq!(coords.len(), 3);
        assert_eq!(coords[0], (8.0, 132.0));
        assert_eq!(coords[1], (280.0, 70.0));
        assert_eq!(coords[2], (552.0, 8.0));
    }

    #[test]
    fn series_index_rounds_to_nearest() {
        // step = (560-16)/2 = 272。x=8+272*0.4 → 0、x=8+272*0.6 → 1。
        assert_eq!(series_index_at(8.0 + 272.0 * 0.4, 3), 0);
        assert_eq!(series_index_at(8.0 + 272.0 * 0.6, 3), 1);
        assert_eq!(series_index_at(9999.0, 3), 2);
        assert_eq!(series_index_at(-50.0, 3), 0);
    }

    #[test]
    fn hours_index_floors() {
        assert_eq!(hours_index_at(0.0, 24), 0);
        assert_eq!(hours_index_at(0.5, 24), 12);
        assert_eq!(hours_index_at(0.999, 24), 23);
        assert_eq!(hours_index_at(1.0, 24), 23);
    }

    #[test]
    fn clamp_pct_bounds() {
        assert_eq!(clamp_pct(5.0, 13.0, 87.0), 13.0);
        assert_eq!(clamp_pct(95.0, 13.0, 87.0), 87.0);
        assert_eq!(clamp_pct(50.0, 13.0, 87.0), 50.0);
    }
}
