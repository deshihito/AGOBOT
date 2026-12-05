//! 植物栽培の Discord 配線（ストア＋操作パネル）。
//! 元: src/core/general/garden/cog.py（GardenCog / GardenView）
//!     src/core/general/garden/garden.py（GardenStore）
//!     src/core/general/garden/render.py（render_garden_png）
//!
//! 呼び出し形態は Python 版に合わせる:
//! - 状態はユーザー単位・全ギルド共通。保存は data/garden.json
//!   （環境変数 GARDEN_DATA_PATH で変更可）に Python 版と同じ形式
//!   {"version": 1, "users": {uid: {"pots": [plant|null ×3],
//!   "records": {grass_harvests, tree_fruits, waterings, prunings,
//!   planted}}}} で持つ。plant は Python 版の dict そのまま
//!   （species / planted_at / growth / updated_at / last_watered_at /
//!   matured_at / fruit_ready_at / trait / form / last_prune_at）。
//! - 成長計算は logic 側（crate::logic::general::garden）の純粋関数だけを
//!   使い、ここでは保存形式との変換と操作の適用だけを行う。
//! - 入口は /general の general:garden（dispatch 値 "garden"）。
//!   パネル内は鉢セレクト（ボタン）＋選択中鉢への操作ボタンで完結する。
//!
//! 庭画像は render.py 相当の PNG（1080×470）を添付し、Embed は
//! テキスト行（Python 版 _pot_line と同内容）＋画像参照にする。
//! フォントが読めない環境では画像なしのテキスト Embed に
//! フォールバックする。個体ごとの見た目のばらつきは Python 版と
//! 同じ決定的乱数（CpythonRandom、seed = planted_at*31 + pot_index、
//! uniform の消費順序も原本どおり）で出す。
//!
//! Python 版との差分:
//! - 保存のフラッシュは DirtyFlush（20件/60秒）でなく変更のたびに行う
//!   （items / lottery と同じ方針）。
//! - パネルの timeout は Python 版 GardenView の 300 秒。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use rand::rngs::StdRng;
use rand::SeedableRng;
use serenity::{
    ButtonStyle, CreateActionRow, CreateAttachment, CreateButton, CreateEmbed,
    CreateInteractionResponse, CreateInteractionResponseMessage, Message,
};

use super::econ::{disable_components, now_secs, wait_owner_action};
use crate::features::game::board::load_board_font;
use crate::features::game::lobby::respond_ephemeral;
use crate::features::{Context, Data, Error};
use crate::logic::general::garden::{
    format_duration, new_plant, plant_status, settle_plant, Plant, Species, Stage,
    BONSAI_FORM_BANDS, BONSAI_TRAITS, POT_COUNT,
};
use crate::logic::general::omikuji::CpythonRandom;
use crate::logic::support::common::Json;
use crate::shared::image::{
    draw_filled_ellipse_box, draw_filled_polygon, draw_filled_rect_box, draw_line, draw_text,
    new_canvas, rgba, to_png_bytes, TextFont,
};
use crate::shared::json_store::{DirtyFlush, JsonStore};
use image::RgbaImage;

/// パネルの色（Python 版 GARDEN_COLOR）。
pub const GARDEN_COLOR: u32 = 0x2E9E5B;
/// パネルのタイムアウト（Python 版 GardenView の timeout=300）。
const PANEL_TIMEOUT: Duration = Duration::from_secs(300);
/// 記録カウンタのキー（Python 版 _RECORD_KEYS と同順）。
const RECORD_KEYS: [&str; 5] = [
    "grass_harvests",
    "tree_fruits",
    "waterings",
    "prunings",
    "planted",
];

/// garden.json の保存先（Python 版 GARDEN_DATA_PATH 優先）。
pub fn garden_path() -> PathBuf {
    match std::env::var_os("GARDEN_DATA_PATH") {
        Some(path) => PathBuf::from(path),
        None => crate::features::game::data_file("garden.json"),
    }
}

/// ユーザー1人分の庭（Python 版 _empty_user の形）。
#[derive(Debug, Clone, PartialEq)]
pub struct GardenUser {
    pub pots: Vec<Option<Plant>>,
    pub records: BTreeMap<String, i64>,
}

impl GardenUser {
    fn empty() -> Self {
        Self {
            pots: vec![None; POT_COUNT],
            records: RECORD_KEYS.iter().map(|key| (key.to_string(), 0)).collect(),
        }
    }

    fn record(&mut self, key: &str) {
        *self.records.entry(key.to_string()).or_insert(0) += 1;
    }
}

/// 植物栽培の配線側ストア（Python 版 GardenStore）。
pub struct GardenFeature {
    file: JsonStore,
    users: BTreeMap<String, GardenUser>,
    rng: StdRng,
}

// ---------------------------------------------------------------------------
// 保存形式との変換（Python 版 _clean_* / plant dict）
// ---------------------------------------------------------------------------

fn json_i64(value: Option<&Json>) -> Option<i64> {
    match value {
        Some(Json::Int(n)) => Some(*n),
        Some(Json::Num(n)) => Some(*n as i64),
        _ => None,
    }
}

fn json_f64(value: Option<&Json>) -> f64 {
    match value {
        Some(Json::Int(n)) => *n as f64,
        Some(Json::Num(n)) => *n,
        _ => 0.0,
    }
}

fn opt_epoch(value: Option<&Json>) -> Option<i64> {
    json_i64(value)
}

fn plant_to_json(plant: &Plant) -> Json {
    let opt = |value: Option<i64>| match value {
        Some(n) => Json::Int(n),
        None => Json::Null,
    };
    Json::Obj(vec![
        (
            "species".to_string(),
            Json::Str(plant.species.id().to_string()),
        ),
        ("planted_at".to_string(), Json::Int(plant.planted_at)),
        ("growth".to_string(), Json::Num(plant.growth)),
        ("updated_at".to_string(), Json::Int(plant.updated_at)),
        ("last_watered_at".to_string(), opt(plant.last_watered_at)),
        ("matured_at".to_string(), opt(plant.matured_at)),
        ("fruit_ready_at".to_string(), opt(plant.fruit_ready_at)),
        (
            "trait".to_string(),
            match plant.trait_ {
                Some(trait_) => Json::Str(trait_.to_string()),
                None => Json::Null,
            },
        ),
        ("form".to_string(), Json::Num(plant.form)),
        ("last_prune_at".to_string(), opt(plant.last_prune_at)),
    ])
}

/// Python 版 _clean_plant: 不正なレコードは None（空き鉢）。
fn plant_from_json(raw: &Json) -> Option<Plant> {
    let species_id = match raw.get("species") {
        Some(Json::Str(text)) => text.clone(),
        _ => return None,
    };
    let species = Species::from_id(&species_id)?;
    let planted_at = json_i64(raw.get("planted_at")).unwrap_or(0);
    let trait_ = if species == Species::Bonsai {
        let raw_trait = match raw.get("trait") {
            Some(Json::Str(text)) => text.as_str(),
            _ => "",
        };
        Some(
            BONSAI_TRAITS
                .iter()
                .copied()
                .find(|trait_| *trait_ == raw_trait)
                .unwrap_or(BONSAI_TRAITS[0]),
        )
    } else {
        None
    };
    Some(Plant {
        species,
        planted_at,
        growth: json_f64(raw.get("growth")),
        updated_at: json_i64(raw.get("updated_at")).unwrap_or(planted_at),
        last_watered_at: opt_epoch(raw.get("last_watered_at")),
        matured_at: opt_epoch(raw.get("matured_at")),
        fruit_ready_at: opt_epoch(raw.get("fruit_ready_at")),
        trait_,
        form: json_f64(raw.get("form")),
        last_prune_at: opt_epoch(raw.get("last_prune_at")),
    })
}

/// Python 版 _clean_user。
fn user_from_json(raw: &Json) -> GardenUser {
    let mut user = GardenUser::empty();
    if let Some(Json::Arr(pots)) = raw.get("pots") {
        for (index, pot) in pots.iter().take(POT_COUNT).enumerate() {
            user.pots[index] = plant_from_json(pot);
        }
    }
    if let Some(records) = raw.get("records") {
        for key in RECORD_KEYS {
            let value = json_i64(records.get(key)).unwrap_or(0).max(0);
            user.records.insert(key.to_string(), value);
        }
    }
    user
}

fn user_to_json(user: &GardenUser) -> Json {
    let pots: Vec<Json> = user
        .pots
        .iter()
        .map(|pot| match pot {
            Some(plant) => plant_to_json(plant),
            None => Json::Null,
        })
        .collect();
    let records: Vec<(String, Json)> = RECORD_KEYS
        .iter()
        .map(|key| {
            (
                key.to_string(),
                Json::Int(user.records.get(*key).copied().unwrap_or(0)),
            )
        })
        .collect();
    Json::Obj(vec![
        ("pots".to_string(), Json::Arr(pots)),
        ("records".to_string(), Json::Obj(records)),
    ])
}

impl GardenFeature {
    /// 既定の保存先で開く。
    pub fn load_default() -> Self {
        Self::load_from(garden_path(), StdRng::from_entropy())
    }

    /// 保存先を指定して開く（テスト用に rng も差し替えられる）。
    pub fn load_from(path: PathBuf, rng: StdRng) -> Self {
        let file = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        let mut users = BTreeMap::new();
        if let Some(Json::Obj(pairs)) = file.state().get("users") {
            for (uid, entry) in pairs {
                users.insert(uid.clone(), user_from_json(entry));
            }
        }
        Self { file, users, rng }
    }

    /// 状態を Python 版と同じ JSON 形式で保存する。
    fn sync(&mut self) {
        let user_pairs: Vec<(String, Json)> = self
            .users
            .iter()
            .map(|(uid, user)| (uid.clone(), user_to_json(user)))
            .collect();
        let root = Json::Obj(vec![
            ("version".to_string(), Json::Int(1)),
            ("users".to_string(), Json::Obj(user_pairs)),
        ]);
        self.file.update(|slot| *slot = root);
        self.file.flush();
    }

    fn ensure_user(&mut self, user_id: &str) -> &mut GardenUser {
        self.users
            .entry(user_id.to_string())
            .or_insert_with(GardenUser::empty)
    }

    /// ユーザーの庭のコピー（表示用。Python 版 snapshot）。
    pub fn snapshot(&self, user_id: &str) -> GardenUser {
        self.users
            .get(user_id)
            .cloned()
            .unwrap_or_else(GardenUser::empty)
    }

    /// 全鉢の成長を確定する（Python 版 settle_user）。変化があれば true。
    pub fn settle_user(&mut self, user_id: &str, now: i64) -> bool {
        let mut changed = false;
        if let Some(user) = self.users.get_mut(user_id) {
            for plant in user.pots.iter_mut().flatten() {
                if settle_plant(plant, now) {
                    changed = true;
                }
            }
        }
        if changed {
            self.sync();
        }
        changed
    }

    /// 空き鉢に植える（Python 版 plant）。埋まっていれば false。
    pub fn plant(&mut self, user_id: &str, pot_index: usize, species: Species, now: i64) -> bool {
        let plant = new_plant(species, now, &mut self.rng);
        let user = self.ensure_user(user_id);
        if pot_index >= POT_COUNT || user.pots[pot_index].is_some() {
            return false;
        }
        user.pots[pot_index] = Some(plant);
        user.record("planted");
        self.sync();
        true
    }

    /// 鉢を空にする（Python 版 clear_pot）。
    pub fn clear_pot(&mut self, user_id: &str, pot_index: usize) -> bool {
        let user = self.ensure_user(user_id);
        if pot_index >= POT_COUNT || user.pots[pot_index].is_none() {
            return false;
        }
        user.pots[pot_index] = None;
        self.sync();
        true
    }

    /// 水やり（Python 版 water）。
    pub fn water(&mut self, user_id: &str, pot_index: usize, now: i64) -> bool {
        let user = self.ensure_user(user_id);
        let Some(Some(plant)) = user.pots.get_mut(pot_index) else {
            return false;
        };
        if !crate::logic::general::garden::apply_water(plant, now) {
            return false;
        }
        user.record("waterings");
        self.sync();
        true
    }

    /// 剪定（Python 版 prune）。
    pub fn prune(&mut self, user_id: &str, pot_index: usize, now: i64) -> bool {
        let user = self.ensure_user(user_id);
        let Some(Some(plant)) = user.pots.get_mut(pot_index) else {
            return false;
        };
        if !crate::logic::general::garden::apply_prune(plant, now) {
            return false;
        }
        user.record("prunings");
        self.sync();
        true
    }

    /// 成熟した草を収穫する（Python 版 harvest_grass）。
    pub fn harvest_grass(&mut self, user_id: &str, pot_index: usize, now: i64) -> bool {
        let user = self.ensure_user(user_id);
        let Some(Some(plant)) = user.pots.get_mut(pot_index) else {
            return false;
        };
        if plant.species != Species::Grass {
            return false;
        }
        settle_plant(plant, now);
        if crate::logic::general::garden::stage_of(plant, now) != Stage::Mature {
            return false;
        }
        user.pots[pot_index] = None;
        user.record("grass_harvests");
        self.sync();
        true
    }

    /// 木の実を取る（Python 版 pick_fruit）。
    pub fn pick_fruit(&mut self, user_id: &str, pot_index: usize, now: i64) -> bool {
        let user = self.ensure_user(user_id);
        let Some(Some(plant)) = user.pots.get_mut(pot_index) else {
            return false;
        };
        if !crate::logic::general::garden::apply_pick_fruit(plant, now) {
            return false;
        }
        user.record("tree_fruits");
        self.sync();
        true
    }
}

// ---------------------------------------------------------------------------
// 庭画像（render.py の render_garden_png）
// ---------------------------------------------------------------------------

/// 庭画像のファイル名（cog.py IMAGE_FILENAME）。
pub const IMAGE_FILENAME: &str = "garden.png";

const WIDTH: i32 = 1080;
const HEIGHT: i32 = 470;
const CELL: i32 = WIDTH / POT_COUNT as i32;
const GROUND_Y: i32 = 412;
const SOIL_Y: i32 = 330;

const BG: (u8, u8, u8) = (247, 243, 232);
const GROUND: (u8, u8, u8) = (222, 210, 182);
const POT_BODY: (u8, u8, u8) = (198, 106, 66);
const POT_RIM: (u8, u8, u8) = (168, 82, 47);
const POT_DARK: (u8, u8, u8) = (146, 68, 38);
const SOIL: (u8, u8, u8) = (96, 66, 44);
const TRUNK: (u8, u8, u8) = (110, 76, 48);
const LEAF: (u8, u8, u8) = (84, 166, 84);
const LEAF_DARK: (u8, u8, u8) = (58, 138, 66);
const LEAF_LIGHT: (u8, u8, u8) = (122, 190, 110);
const GRASS: (u8, u8, u8) = (74, 160, 80);
const FRUIT: (u8, u8, u8) = (226, 72, 61);
const FLOWER: (u8, u8, u8) = (245, 197, 66);
const TEXT: (u8, u8, u8) = (62, 54, 44);
const TEXT_SUB: (u8, u8, u8) = (122, 110, 94);

/// 中央寄せでテキストを描く（y は上端。render.py の _centered）。
fn draw_centered(
    img: &mut RgbaImage,
    cx: i32,
    y: i32,
    text: &str,
    font: &TextFont,
    size: f32,
    color: (u8, u8, u8),
) {
    let width = font.text_width(text, size);
    draw_text(
        img,
        (cx as f32 - width / 2.0).round() as i32,
        y,
        text,
        font,
        size,
        rgba(color),
    );
}

fn ellipse(img: &mut RgbaImage, x0: f64, y0: f64, x1: f64, y1: f64, color: (u8, u8, u8)) {
    draw_filled_ellipse_box(img, x0 as i32, y0 as i32, x1 as i32, y1 as i32, rgba(color));
}

fn line(img: &mut RgbaImage, x0: f64, y0: f64, x1: f64, y1: f64, color: (u8, u8, u8), width: u32) {
    draw_line(
        img,
        x0 as i32,
        y0 as i32,
        x1 as i32,
        y1 as i32,
        rgba(color),
        width,
    );
}

/// 鉢と土（render.py の _draw_pot。盆栽は浅く広い鉢）。
fn draw_pot(img: &mut RgbaImage, cx: i32, bonsai: bool) {
    let cx = cx as f64;
    ellipse(
        img,
        cx - 88.0,
        (GROUND_Y - 8) as f64,
        cx + 88.0,
        (GROUND_Y + 10) as f64,
        (232, 222, 198),
    );
    if bonsai {
        draw_filled_rect_box(
            img,
            (cx - 92.0) as i32,
            SOIL_Y + 6,
            (cx + 92.0) as i32,
            SOIL_Y + 16,
            rgba(POT_RIM),
        );
        draw_filled_polygon(
            img,
            &[
                ((cx - 88.0) as i32, SOIL_Y + 16),
                ((cx + 88.0) as i32, SOIL_Y + 16),
                ((cx + 74.0) as i32, SOIL_Y + 52),
                ((cx - 74.0) as i32, SOIL_Y + 52),
            ],
            rgba(POT_BODY),
        );
        ellipse(
            img,
            cx - 88.0,
            (SOIL_Y - 4) as f64,
            cx + 88.0,
            (SOIL_Y + 12) as f64,
            SOIL,
        );
    } else {
        draw_filled_rect_box(
            img,
            (cx - 78.0) as i32,
            SOIL_Y - 2,
            (cx + 78.0) as i32,
            SOIL_Y + 12,
            rgba(POT_RIM),
        );
        draw_filled_polygon(
            img,
            &[
                ((cx - 72.0) as i32, SOIL_Y + 12),
                ((cx + 72.0) as i32, SOIL_Y + 12),
                ((cx + 54.0) as i32, GROUND_Y - 2),
                ((cx - 54.0) as i32, GROUND_Y - 2),
            ],
            rgba(POT_BODY),
        );
        line(
            img,
            cx - 66.0,
            (SOIL_Y + 34) as f64,
            cx + 66.0,
            (SOIL_Y + 34) as f64,
            POT_DARK,
            3,
        );
        ellipse(
            img,
            cx - 76.0,
            (SOIL_Y - 10) as f64,
            cx + 76.0,
            (SOIL_Y + 6) as f64,
            SOIL,
        );
    }
}

fn draw_seed(img: &mut RgbaImage, cx: i32) {
    let cx = cx as f64;
    ellipse(
        img,
        cx - 26.0,
        (SOIL_Y - 6) as f64,
        cx + 26.0,
        (SOIL_Y + 4) as f64,
        (110, 84, 56),
    );
    ellipse(
        img,
        cx - 7.0,
        (SOIL_Y - 12) as f64,
        cx + 7.0,
        (SOIL_Y - 2) as f64,
        (150, 108, 62),
    );
    ellipse(
        img,
        cx - 2.0,
        (SOIL_Y - 16) as f64,
        cx + 3.0,
        (SOIL_Y - 8) as f64,
        LEAF,
    );
}

fn draw_sprout(img: &mut RgbaImage, cx: i32) {
    // 原本 _draw_sprout は rng を受け取るが消費しない。
    let cx = cx as f64;
    line(
        img,
        cx,
        (SOIL_Y - 4) as f64,
        cx,
        (SOIL_Y - 30) as f64,
        LEAF_DARK,
        4,
    );
    for side in [-1.0f64, 1.0] {
        let tip_x = cx + side * 16.0;
        ellipse(
            img,
            tip_x - 10.0,
            (SOIL_Y - 44) as f64,
            tip_x + 10.0,
            (SOIL_Y - 28) as f64,
            LEAF,
        );
    }
    ellipse(
        img,
        cx - 4.0,
        (SOIL_Y - 48) as f64,
        cx + 4.0,
        (SOIL_Y - 38) as f64,
        LEAF_LIGHT,
    );
}

fn draw_grass(img: &mut RgbaImage, cx: i32, rng: &mut CpythonRandom, mature: bool) {
    let cx = cx as f64;
    let blades = if mature { 11 } else { 7 };
    for _ in 0..blades {
        let bx = cx + rng.uniform(-46.0, 46.0);
        let height = if mature {
            rng.uniform(64.0, 108.0)
        } else {
            rng.uniform(34.0, 62.0)
        };
        let lean = rng.uniform(-16.0, 16.0);
        let (mid_x, mid_y) = (bx + lean * 0.4, SOIL_Y as f64 - height * 0.55);
        let (tip_x, tip_y) = (bx + lean, SOIL_Y as f64 - height);
        line(img, bx, (SOIL_Y - 2) as f64, mid_x, mid_y, GRASS, 5);
        line(img, mid_x, mid_y, tip_x, tip_y, GRASS, 4);
    }
    if mature {
        for _ in 0..3 {
            let fx = cx + rng.uniform(-40.0, 40.0);
            let fy = SOIL_Y as f64 - rng.uniform(74.0, 104.0);
            line(img, fx, (SOIL_Y - 2) as f64, fx, fy, LEAF_DARK, 2);
            ellipse(img, fx - 5.0, fy - 5.0, fx + 5.0, fy + 5.0, FLOWER);
        }
    }
}

fn draw_tree(img: &mut RgbaImage, cx: i32, rng: &mut CpythonRandom, mature: bool, fruit: bool) {
    let cx = cx as f64;
    let trunk_h = if mature { 96 } else { 62 };
    let top_y = SOIL_Y - trunk_h;
    let half = if mature { 11 } else { 7 };
    draw_filled_polygon(
        img,
        &[
            ((cx - half as f64) as i32, SOIL_Y),
            ((cx + half as f64) as i32, SOIL_Y),
            ((cx + (half / 2) as f64) as i32, top_y),
            ((cx - (half / 2) as f64) as i32, top_y),
        ],
        rgba(TRUNK),
    );
    let r = if mature { 52.0f64 } else { 34.0 };
    let cy = top_y as f64 - r + 14.0;
    let offsets = [
        (-r * 0.7, 6.0),
        (r * 0.7, 6.0),
        (0.0, -r * 0.55),
        (-r * 0.35, -r * 0.2),
        (r * 0.35, -r * 0.2),
    ];
    for (i, (ox, oy)) in offsets.iter().enumerate() {
        let color = if i % 2 == 0 { LEAF } else { LEAF_DARK };
        ellipse(
            img,
            cx + ox - r * 0.62,
            cy + oy - r * 0.62,
            cx + ox + r * 0.62,
            cy + oy + r * 0.62,
            color,
        );
    }
    ellipse(
        img,
        cx - r * 0.3,
        cy - r * 0.75,
        cx + r * 0.3,
        cy - r * 0.15,
        LEAF_LIGHT,
    );
    if fruit {
        for _ in 0..6 {
            let ang = rng.uniform(0.0, std::f64::consts::TAU);
            let rad = rng.uniform(6.0, r * 0.8);
            let (fx, fy) = (cx + ang.cos() * rad, cy + ang.sin() * rad * 0.8);
            ellipse(img, fx - 6.0, fy - 6.0, fx + 6.0, fy + 6.0, FRUIT);
            ellipse(img, fx - 2.0, fy - 3.0, fx + 1.0, fy, (255, 170, 150));
        }
    }
}

/// 樹形ごとの幹の中心線（render.py の _bonsai_trunk_points）。
fn bonsai_trunk_points(trait_: &str, cx: f64, base_y: f64, height: f64) -> Vec<(f64, f64)> {
    let steps = 24;
    let mut points = Vec::new();
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        let (x, y) = match trait_ {
            "斜幹" => (cx + 34.0 * t, base_y - height * t),
            "曲幹" => (
                cx + 26.0 * (t * std::f64::consts::PI * 1.6).sin(),
                base_y - height * t,
            ),
            "懸崖" => {
                if t < 0.3 {
                    let s = t / 0.3;
                    (cx + 20.0 * s, base_y - height * 0.34 * s)
                } else {
                    let s = (t - 0.3) / 0.7;
                    (
                        cx + 20.0 + 44.0 * s,
                        base_y - height * 0.34 + (height * 0.95) * s * s,
                    )
                }
            }
            _ => (cx + 3.0 * (t * 5.0).sin(), base_y - height * t),
        };
        points.push((x, y));
    }
    points
}

fn draw_bonsai(img: &mut RgbaImage, cx: i32, plant: &Plant, now: i64) {
    // 原本 _draw_bonsai は rng を受け取るが消費しない。
    let cx = cx as f64;
    let status = plant_status(plant, now);
    if status.stage != Stage::Mature {
        // 成木までは若木として小さく描く。
        let height = if status.stage == Stage::Sprout {
            30
        } else {
            52
        };
        draw_filled_polygon(
            img,
            &[
                ((cx - 5.0) as i32, SOIL_Y),
                ((cx + 5.0) as i32, SOIL_Y),
                ((cx + 2.0) as i32, SOIL_Y - height),
                ((cx - 2.0) as i32, SOIL_Y - height),
            ],
            rgba(TRUNK),
        );
        let pads = if status.stage == Stage::Sprout { 1 } else { 2 };
        for i in 0..pads {
            let ox = (i as f64 - (pads - 1) as f64 / 2.0) * 30.0;
            ellipse(
                img,
                cx + ox - 24.0,
                (SOIL_Y - height - 20) as f64,
                cx + ox + 24.0,
                (SOIL_Y - height + 2) as f64,
                if i % 2 == 0 { LEAF } else { LEAF_DARK },
            );
        }
        return;
    }
    let band_index = BONSAI_FORM_BANDS
        .iter()
        .position(|(_, label)| Some(*label) == status.form_band)
        .unwrap_or(BONSAI_FORM_BANDS.len() - 1) as i32;
    // 帯が上がるほど幹は太く、葉（棚）は増えて大きくなる。
    let width = 13 - band_index;
    let height = 92.0f64;
    let points = bonsai_trunk_points(
        status.trait_.unwrap_or("直幹"),
        cx,
        (SOIL_Y - 2) as f64,
        height,
    );
    for i in 0..points.len() - 1 {
        let w = (width as f64 * (1.0 - i as f64 / points.len() as f64) + 3.0) as i32;
        line(
            img,
            points[i].0,
            points[i].1,
            points[i + 1].0,
            points[i + 1].1,
            TRUNK,
            w.max(3) as u32,
        );
    }
    let pads = 2 + (4 - band_index);
    let pad_r = (20 + (4 - band_index) * 3) as f64;
    let mut anchors: Vec<(f64, f64)> = [0.45f64, 0.65, 0.82, 0.93, 1.0]
        .iter()
        .map(|f| points[((points.len() as f64 * f) as usize).min(points.len() - 1)])
        .take(pads as usize)
        .collect();
    anchors.push(points[points.len() - 1]);
    let mut seen: Vec<(f64, f64)> = Vec::new();
    for (ax, ay) in anchors {
        if seen
            .iter()
            .any(|(sx, sy)| (ax - sx).abs() < 12.0 && (ay - sy).abs() < 8.0)
        {
            continue;
        }
        seen.push((ax, ay));
        ellipse(
            img,
            ax - pad_r,
            ay - pad_r * 0.45,
            ax + pad_r,
            ay + pad_r * 0.45,
            LEAF_DARK,
        );
        ellipse(
            img,
            ax - pad_r * 0.7,
            ay - pad_r * 0.55,
            ax + pad_r * 0.7,
            ay + pad_r * 0.2,
            LEAF,
        );
    }
}

/// 鉢ラベル（render.py の _pot_label）。
fn pot_label(plant: Option<&Plant>, now: i64) -> String {
    let Some(plant) = plant else {
        return "空き".to_string();
    };
    let status = plant_status(plant, now);
    if plant.species == Species::Bonsai && status.stage == Stage::Mature {
        return format!(
            "盆栽（{}）・{}",
            status.trait_.unwrap_or(""),
            status.form_band.unwrap_or("")
        );
    }
    let mut label = format!("{}・{}", status.species_name, status.stage_label);
    if status.fruit_ready {
        label += "・実がなっている";
    }
    label
}

/// 庭画像（render.py の render_garden_png）。
pub fn render_garden_png(font: &TextFont, user: &GardenUser, now: i64) -> Vec<u8> {
    let mut img = new_canvas(WIDTH as u32, HEIGHT as u32, BG);
    draw_filled_rect_box(
        &mut img,
        0,
        GROUND_Y + 8,
        WIDTH - 1,
        HEIGHT - 1,
        rgba(GROUND),
    );
    for index in 0..POT_COUNT {
        let cx = CELL * index as i32 + CELL / 2;
        let plant = user.pots.get(index).and_then(|p| p.as_ref());
        draw_centered(
            &mut img,
            cx,
            18,
            &format!("鉢{}", index + 1),
            font,
            24.0,
            TEXT_SUB,
        );
        draw_pot(
            &mut img,
            cx,
            plant.map(|p| p.species == Species::Bonsai).unwrap_or(false),
        );
        if let Some(plant) = plant {
            // 原本: random.Random(int(planted_at) * 31 + index)。
            let seed = (plant.planted_at * 31 + index as i64).unsigned_abs();
            let mut rng = CpythonRandom::from_int_seed(seed);
            let status = plant_status(plant, now);
            match status.stage {
                Stage::Seed => draw_seed(&mut img, cx),
                Stage::Sprout => draw_sprout(&mut img, cx),
                _ => match plant.species {
                    Species::Grass => {
                        draw_grass(&mut img, cx, &mut rng, status.stage == Stage::Mature)
                    }
                    Species::Tree => draw_tree(
                        &mut img,
                        cx,
                        &mut rng,
                        status.stage == Stage::Mature,
                        status.fruit_ready,
                    ),
                    Species::Bonsai => draw_bonsai(&mut img, cx, plant, now),
                },
            }
        }
        draw_centered(
            &mut img,
            cx,
            HEIGHT - 42,
            &pot_label(plant, now),
            font,
            25.0,
            TEXT,
        );
    }
    to_png_bytes(&img)
}

/// フォントを読み、庭画像を描く。フォントが無ければ None
/// （呼び出し側は画像なし Embed にフォールバックする）。
pub fn garden_png(user: &GardenUser, now: i64) -> Option<Vec<u8>> {
    let font = load_board_font()?;
    Some(render_garden_png(&font, user, now))
}

// ---------------------------------------------------------------------------
// パネル（Python 版 GardenView）
// ---------------------------------------------------------------------------

/// パネル本文の鉢1行分（Python 版 _pot_line）。
pub fn pot_line(index: usize, plant: Option<&Plant>, now: i64) -> String {
    let Some(plant) = plant else {
        return format!("**鉢{}**: 空き", index + 1);
    };
    let status = plant_status(plant, now);
    let mut parts = vec![format!(
        "**鉢{}**: {}（{}）",
        index + 1,
        status.species_name,
        status.stage_label
    )];
    if plant.species == Species::Bonsai {
        if let Some(trait_) = status.trait_ {
            parts.push(format!("樹形: {trait_}"));
        }
        if status.stage == Stage::Mature {
            let mut detail = format!(
                "樹形値 {:.0}（{}）",
                status.form_points,
                status.form_band.unwrap_or("")
            );
            if let Some(to_next) = status.points_to_next_band {
                if to_next > 0.0 {
                    detail += &format!("、あと{to_next:.0}で格が上がります");
                }
            }
            parts.push(detail);
        }
    }
    if status.fruit_ready {
        parts.push("実がなっています".to_string());
    } else if let Some(seconds) = status.fruit_in_seconds {
        parts.push(format!("実まで{}", format_duration(seconds as f64)));
    } else if let Some(seconds) = status.seconds_to_next_stage {
        parts.push(format!("次の段階まで{}", format_duration(seconds as f64)));
    }
    parts.join(" — ")
}

/// 庭パネルの Embed（Python 版 GardenView.embed）。
/// `with_image` のとき添付 PNG への画像参照を持たせる。
pub fn garden_embed(user: &GardenUser, now: i64, with_image: bool) -> CreateEmbed {
    let mut lines: Vec<String> = (0..POT_COUNT)
        .map(|index| pot_line(index, user.pots.get(index).and_then(|p| p.as_ref()), now))
        .collect();
    let record = |key: &str| user.records.get(key).copied().unwrap_or(0);
    lines.push(format!(
        "-# 記録: 草の収穫 {}回 ・ 木の実 {}個 ・ 水やり {}回 ・ 剪定 {}回",
        record("grass_harvests"),
        record("tree_fruits"),
        record("waterings"),
        record("prunings"),
    ));
    let embed = CreateEmbed::new()
        .title("🌱 grass simulator")
        .description(lines.join("\n"))
        .color(GARDEN_COLOR);
    if with_image {
        embed.image(format!("attachment://{IMAGE_FILENAME}"))
    } else {
        embed
    }
}

/// パネルのコンポーネント（Python 版 GardenView.refresh）。
/// 1行目: 鉢セレクト、2行目: 選択中鉢への操作。
pub fn garden_components(
    user: &GardenUser,
    selected: usize,
    armed_remove: bool,
    now: i64,
) -> Vec<CreateActionRow> {
    let pot_buttons: Vec<CreateButton> = (0..POT_COUNT)
        .map(|index| {
            CreateButton::new(format!("garden:pot:{index}"))
                .label(format!("鉢{}", index + 1))
                .style(if index == selected {
                    ButtonStyle::Primary
                } else {
                    ButtonStyle::Secondary
                })
        })
        .collect();
    let mut actions: Vec<CreateButton> = Vec::new();
    let plant = user.pots.get(selected).and_then(|p| p.as_ref());
    match plant {
        None => {
            for species in crate::logic::general::garden::ALL_SPECIES {
                actions.push(
                    CreateButton::new(format!("garden:plant:{}", species.id()))
                        .label(format!("{}を植える", species.name()))
                        .style(ButtonStyle::Success),
                );
            }
        }
        Some(plant) => {
            let status = plant_status(plant, now);
            if status.can_water {
                actions.push(
                    CreateButton::new("garden:water")
                        .label("水やり")
                        .style(ButtonStyle::Primary),
                );
            } else if plant.species == Species::Bonsai || status.stage != Stage::Mature {
                actions.push(
                    CreateButton::new("garden:water")
                        .label("水やり")
                        .style(ButtonStyle::Primary)
                        .disabled(true),
                );
            }
            if plant.species == Species::Grass && status.stage == Stage::Mature {
                actions.push(
                    CreateButton::new("garden:harvest")
                        .label("収穫する")
                        .style(ButtonStyle::Primary),
                );
            }
            if plant.species == Species::Tree && status.stage == Stage::Mature {
                actions.push(
                    CreateButton::new("garden:pick")
                        .label("実を取る")
                        .style(ButtonStyle::Primary)
                        .disabled(!status.fruit_ready),
                );
            }
            if plant.species == Species::Bonsai && status.stage == Stage::Mature {
                actions.push(
                    CreateButton::new("garden:prune")
                        .label("剪定")
                        .style(ButtonStyle::Primary)
                        .disabled(!status.can_prune),
                );
            }
            if armed_remove {
                actions.push(
                    CreateButton::new("garden:remove_confirm")
                        .label("本当に抜く")
                        .style(ButtonStyle::Danger),
                );
            } else {
                actions.push(
                    CreateButton::new("garden:remove")
                        .label("抜く")
                        .style(ButtonStyle::Secondary),
                );
            }
        }
    }
    let mut rows = vec![CreateActionRow::Buttons(pot_buttons)];
    if !actions.is_empty() {
        rows.push(CreateActionRow::Buttons(actions));
    }
    rows
}

/// 現在のスナップショットでパネルメッセージを描き直す。
async fn refresh_panel(
    http: &serenity::Context,
    data: &Data,
    message: &Message,
    owner: u64,
    selected: usize,
    armed_remove: bool,
) {
    let now = now_secs();
    let user = {
        let mut garden = data.garden.lock().unwrap();
        garden.settle_user(&owner.to_string(), now);
        garden.snapshot(&owner.to_string())
    };
    let png = garden_png(&user, now);
    let mut edit = serenity::EditMessage::new()
        .embed(garden_embed(&user, now, png.is_some()))
        .components(garden_components(&user, selected, armed_remove, now))
        .remove_all_attachments();
    if let Some(bytes) = png {
        edit = edit.new_attachment(CreateAttachment::bytes(bytes, IMAGE_FILENAME.to_string()));
    }
    let _ = message
        .channel_id
        .edit_message(http, message.id, edit)
        .await;
}

/// 庭パネルを進行する（Python 版 GardenView）。
pub async fn drive_garden_panel(
    ctx: &Context<'_>,
    data: &Data,
    message: Message,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let mut selected: usize = 0;
    let mut armed_remove = false;
    loop {
        let Some(interaction) =
            wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            disable_components(http, &message).await;
            return Ok(());
        };
        let custom_id = interaction.data.custom_id.clone();
        interaction
            .create_response(
                http,
                CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
            )
            .await?;
        let now = now_secs();
        let uid = owner.to_string();
        if let Some(index) = custom_id
            .strip_prefix("garden:pot:")
            .and_then(|value| value.parse::<usize>().ok())
        {
            if index < POT_COUNT {
                selected = index;
                armed_remove = false;
            }
        } else if let Some(species_id) = custom_id.strip_prefix("garden:plant:") {
            if let Some(species) = Species::from_id(species_id) {
                let mut garden = data.garden.lock().unwrap();
                garden.plant(&uid, selected, species, now);
            }
            armed_remove = false;
        } else {
            match custom_id.as_str() {
                "garden:water" => {
                    let mut garden = data.garden.lock().unwrap();
                    garden.water(&uid, selected, now);
                }
                "garden:harvest" => {
                    let mut garden = data.garden.lock().unwrap();
                    garden.harvest_grass(&uid, selected, now);
                }
                "garden:pick" => {
                    let mut garden = data.garden.lock().unwrap();
                    garden.pick_fruit(&uid, selected, now);
                }
                "garden:prune" => {
                    let mut garden = data.garden.lock().unwrap();
                    garden.prune(&uid, selected, now);
                }
                "garden:remove" => {
                    armed_remove = true;
                }
                "garden:remove_confirm" => {
                    let mut garden = data.garden.lock().unwrap();
                    garden.clear_pot(&uid, selected);
                    armed_remove = false;
                }
                _ => {}
            }
        }
        refresh_panel(http, data, &message, owner, selected, armed_remove).await;
    }
}

/// /general パネル（dispatch 値 "garden"）から庭パネルを開く入口。
pub async fn open_panel(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
        )
        .await?;
    let now = now_secs();
    let user = {
        let mut garden = data.garden.lock().unwrap();
        garden.settle_user(&owner.to_string(), now);
        garden.snapshot(&owner.to_string())
    };
    let png = garden_png(&user, now);
    let mut builder = serenity::CreateMessage::new()
        .embed(garden_embed(&user, now, png.is_some()))
        .components(garden_components(&user, 0, false, now));
    if let Some(bytes) = png {
        builder = builder.add_file(CreateAttachment::bytes(bytes, IMAGE_FILENAME.to_string()));
    }
    let message = interaction.channel_id.send_message(http, builder).await?;
    drive_garden_panel(ctx, data, message, owner).await
}

/// DM 等で interaction が無い文脈向けの案内（panel 側の保険）。
pub async fn open_panel_unavailable(
    http: &serenity::Context,
    interaction: &serenity::ComponentInteraction,
) -> Result<(), Error> {
    respond_ephemeral(http, interaction, "植物栽培はサーバー内でのみ使えます。").await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_feature() -> (GardenFeature, PathBuf) {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "agobot-garden-test-{}-{n}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        (
            GardenFeature::load_from(path.clone(), StdRng::seed_from_u64(11)),
            path,
        )
    }

    #[test]
    fn species_id_parsing() {
        assert_eq!(Species::from_id("grass"), Some(Species::Grass));
        assert_eq!(Species::from_id("nope"), None);
    }

    #[test]
    fn plant_water_harvest_and_persistence() {
        let (mut feature, path) = temp_feature();
        let now = 1_800_000_000;
        assert!(feature.plant("42", 0, Species::Grass, now));
        // 埋まった鉢には植えられない。
        assert!(!feature.plant("42", 0, Species::Tree, now));
        assert!(feature.water("42", 0, now));
        // クールダウン中は水やりできない。
        assert!(!feature.water("42", 0, now + 60));
        // 成熟後に収穫すると鉢が空き、記録が増える。
        assert!(feature.harvest_grass("42", 0, now + 12 * 3600));
        let snapshot = feature.snapshot("42");
        assert!(snapshot.pots[0].is_none());
        assert_eq!(snapshot.records["grass_harvests"], 1);
        assert_eq!(snapshot.records["waterings"], 1);
        assert_eq!(snapshot.records["planted"], 1);
        drop(feature);
        let reopened = GardenFeature::load_from(path.clone(), StdRng::seed_from_u64(11));
        assert_eq!(reopened.snapshot("42").records["grass_harvests"], 1);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn plant_json_roundtrip_keeps_python_keys() {
        let (mut feature, path) = temp_feature();
        let now = 1_800_000_000;
        assert!(feature.plant("42", 1, Species::Bonsai, now));
        let raw = std::fs::read_to_string(&path).unwrap();
        // Python 版の保存キー名がそのまま出ていること。
        for key in [
            "\"species\"",
            "\"planted_at\"",
            "\"growth\"",
            "\"updated_at\"",
            "\"last_watered_at\"",
            "\"matured_at\"",
            "\"fruit_ready_at\"",
            "\"trait\"",
            "\"form\"",
            "\"last_prune_at\"",
            "\"version\"",
            "\"users\"",
            "\"pots\"",
            "\"records\"",
        ] {
            assert!(raw.contains(key), "missing key {key} in {raw}");
        }
        let reopened = GardenFeature::load_from(path.clone(), StdRng::seed_from_u64(11));
        let plant = reopened.snapshot("42").pots[1].clone().unwrap();
        assert_eq!(plant.species, Species::Bonsai);
        assert!(plant.trait_.is_some());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn garden_png_renders_1080x470() {
        let Some(font) = load_board_font() else {
            return; // フォント無し環境では skip
        };
        let (mut feature, path) = temp_feature();
        let now = 1_800_000_000;
        // 成熟した草・実のなった木・空き鉢で全分岐を踏む。
        assert!(feature.plant("42", 0, Species::Grass, now - 12 * 3600));
        assert!(feature.plant("42", 1, Species::Tree, now - 200 * 3600));
        let user = feature.snapshot("42");
        let png = render_garden_png(&font, &user, now);
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!((img.width(), img.height()), (1080, 470));
        // 同じ状態からは決定的に同じ PNG になる（乱数の消費順序が固定）。
        let png2 = render_garden_png(&font, &user, now);
        assert_eq!(png, png2);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn pot_line_for_empty_and_planted() {
        assert_eq!(pot_line(0, None, 1_800_000_000), "**鉢1**: 空き");
        let mut rng = StdRng::seed_from_u64(3);
        let plant = new_plant(Species::Tree, 1_800_000_000, &mut rng);
        let line = pot_line(1, Some(&plant), 1_800_000_000);
        assert!(line.starts_with("**鉢2**: 木（種）"), "{line}");
    }
}
