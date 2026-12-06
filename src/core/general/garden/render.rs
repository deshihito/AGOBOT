//! 植物栽培の庭画像（PIL 描画）。
//!
//! 3鉢を横に並べ、種類×成長段階で絵が変わる1枚絵を返す。段階の差が
//! 一目で分かることを優先し、装飾は最小限のフラットな描画に留める。
//! フォントは盤面画像・fujo 分析と同じリポジトリ同梱 font.ttf。
//! 個体ごとの見た目のばらつきは planted_at を種にした決定的な乱数で出す
//! （同じ植物は開くたびに同じ姿になる）。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/garden/render.py:10:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/general/garden/render.py:12:0)

// UNIMPLEMENTED: import math (/home/hatch/workspace/BOT-xlate-src/core/general/garden/render.py:13:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/general/garden/render.py:14:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/general/garden/render.py:16:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/core/general/garden/render.py:18:0)

// UNIMPLEMENTED: import core.general.garden (/home/hatch/workspace/BOT-xlate-src/core/general/garden/render.py:19:0)

const WIDTH: i64 = 1080;

const HEIGHT: i64 = 470;

const GROUND_Y: i64 = 412;

const SOIL_Y: i64 = 330;

const _BG: (i64, i64, i64) = (247, 243, 232);

const _GROUND: (i64, i64, i64) = (222, 210, 182);

const _POT_BODY: (i64, i64, i64) = (198, 106, 66);

const _POT_RIM: (i64, i64, i64) = (168, 82, 47);

const _POT_DARK: (i64, i64, i64) = (146, 68, 38);

const _SOIL: (i64, i64, i64) = (96, 66, 44);

const _TRUNK: (i64, i64, i64) = (110, 76, 48);

const _TRUNK_DARK: (i64, i64, i64) = (88, 58, 36);

const _LEAF: (i64, i64, i64) = (84, 166, 84);

const _LEAF_DARK: (i64, i64, i64) = (58, 138, 66);

const _LEAF_LIGHT: (i64, i64, i64) = (122, 190, 110);

const _GRASS: (i64, i64, i64) = (74, 160, 80);

const _FRUIT: (i64, i64, i64) = (226, 72, 61);

const _FLOWER: (i64, i64, i64) = (245, 197, 66);

const _TEXT: (i64, i64, i64) = (62, 54, 44);

const _TEXT_SUB: (i64, i64, i64) = (122, 110, 94);

// UNIMPLEMENTED: function _font: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/general/garden/render.py:47:0)

// UNIMPLEMENTED: function _centered: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/garden/render.py:56:0)

// UNIMPLEMENTED: function _draw_pot: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/garden/render.py:61:0)

// UNIMPLEMENTED: function _draw_seed: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/garden/render.py:83:0)

// UNIMPLEMENTED: function _draw_sprout: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/garden/render.py:89:0)

// UNIMPLEMENTED: function _draw_grass: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/garden/render.py:97:0)

// UNIMPLEMENTED: function _draw_tree: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/garden/render.py:115:0)

fn _bonsai_trunk_points(r#trait: String, cx: f64, base_y: f64, height: f64) -> Vec<(f64, f64)> {
    "樹形ごとの幹の中心線（根元→梢）を返す。";
    let mut steps = 24;
    let mut points = vec![];
    for i in 0..steps + 1 {
        let mut t = i / steps;
        let mut y = base_y - height * (t as f64);
        if r#trait == "斜幹" {
            let mut x = cx + (34 * t as f64);
        } else if r#trait == "曲幹" {
            x = cx + (26 * math::sin((t * math.pi as f64) * 1.6) as f64);
        } else if r#trait == "懸崖" {
            if t < 0.3 {
                x = cx + (20 * (t as f64) / 0.3 as f64);
                y = base_y - height * 0.34 * ((t as f64) / 0.3 as f64);
            } else {
                let mut s = ((t as f64) - 0.3 as f64) / 0.7;
                x = cx + 20.0 + (44 * s as f64);
                y = base_y - height * 0.34 + height * 0.95 * (s as f64) * (s as f64);
            }
        } else {
            x = cx + (3 * math::sin((t as f64) * 5.0) as f64);
        }
        points.push((x, y));
    }
    points
}

// UNIMPLEMENTED: function _draw_bonsai: parameter `draw` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/garden/render.py:167:0)

fn _pot_label(plant: Option<HashMap<String, Any>>, now: i64) -> String {
    if plant == () {
        return "空き".to_string();
    }
    let mut status = core.plant_status(plant, now);
    if plant["species"] == "bonsai" && status.stage == core.STAGE_MATURE {
        return format!("盆栽（{}）・{}", status.r#trait, status.form_band);
    }
    let mut label = format!("{}・{}", status.species_name, status.stage_label);
    if status.fruit_ready {
        label += "・実がなっている";
    }
    label
}

fn render_garden_png(pots: Vec<Option<HashMap<String, Any>>>, now: i64) -> Vec<u8> {
    "3鉢ぶんの庭を1枚の PNG にして返す。";
    // UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/core/general/garden/render.py:219:4)
    let mut image = Image.new("RGB", (WIDTH, HEIGHT), _BG);
    let mut draw = ImageDraw.Draw(image);
    draw.rectangle((0, GROUND_Y + 8, WIDTH, HEIGHT));
    let mut title_font = _font(24);
    let mut label_font = _font(25);
    for index in 0..core.POT_COUNT {
        let mut cx = CELL * index + CELL / 2;
        let mut plant = if index < (pots.len() as i64) {
            pots[(index) as usize]
        } else {
            ()
        };
        _centered(
            draw,
            cx,
            18.0,
            format!("鉢{}", index + 1),
            title_font,
            _TEXT_SUB,
        );
        _draw_pot(draw, cx);
        if plant != () {
            let mut rng = random::Random((plant["planted_at"] as i64) * 31 + index);
            let mut status = core.plant_status(plant, now);
            if status.stage == core.STAGE_SEED {
                _draw_seed(draw, cx);
            } else if status.stage == core.STAGE_SPROUT {
                _draw_sprout(draw, cx, rng);
            } else if plant["species"] == "grass" {
                _draw_grass(draw, cx, rng);
            } else if plant["species"] == "tree" {
                _draw_tree(draw, cx, rng);
            } else {
                _draw_bonsai(draw, cx, rng, plant, now);
            }
        }
        _centered(
            draw,
            cx,
            (HEIGHT - 42 as f64),
            _pot_label(plant, now),
            label_font,
            _TEXT,
        );
    }
    let mut buffer = io::BytesIO();
    image.save(buffer);
    buffer.getvalue()
}

fn main() {
    let mut _FONT_PATH = data_paths.repo_root() / "font.ttf";
    let mut CELL = WIDTH / core.POT_COUNT;
}
