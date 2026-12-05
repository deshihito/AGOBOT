//! ロビー（1F/2F/3F）・テントの室内空間データ（純粋ロジック）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/lobby.ts + lobby-floors.ts + tent.ts。
//! 形状・床種は TS の図形和集合をそのまま移植し、オブジェクト配置は
//! 原本 TS を Node で実行してダンプした機械生成データ（wb_lobby_data）を使う。
//! 検証は原本のタイルチェックサム（FNV-1a）との照合テストで行う。

use std::collections::HashSet;

use crate::wb_lobby_data::{LOBBY2_OBJECTS, LOBBY3_OBJECTS, LOBBY_OBJECTS};

pub const L_VOID: u8 = 0;
pub const L_WALL: u8 = 1;
pub const L_MARBLE: u8 = 2;
pub const L_PLAZA: u8 = 3;
pub const L_RING: u8 = 4;
pub const L_CARPET: u8 = 5;
pub const L_WOOD: u8 = 6;
pub const L_SAND: u8 = 7;
pub const L_DARK: u8 = 8;
pub const L_CHECK: u8 = 9;

pub const LOBBY_W: i32 = 224;
pub const LOBBY_H: i32 = 136;
pub const LOBBY2_W: i32 = 40;
pub const LOBBY2_H: i32 = 28;
pub const LOBBY3_W: i32 = 32;
pub const LOBBY3_H: i32 = 24;

/// ロビーのオブジェクト（lobby.ts の LobbyObject）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LobbyObj {
    pub sprite: &'static str,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub solid: bool,
    pub secret: bool,
    pub station: Option<&'static str>,
    pub genre: Option<&'static str>,
    pub arcade: Option<&'static str>,
}

/// 室内空間のデータ（lobby.ts の LobbyData から moveMap を除いた形）。
#[derive(Debug, Clone)]
pub struct InteriorData {
    pub width: i32,
    pub height: i32,
    /// 床タイル（行優先、L_*）。
    pub tiles: Vec<u8>,
    pub objects: Vec<LobbyObj>,
    /// 店員 NPC のタイル位置。
    pub npcs: Vec<(i32, i32)>,
    /// 固体オブジェクトのタイル集合。
    pub blocked: HashSet<(i32, i32)>,
}

impl InteriorData {
    pub fn tile_at(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return L_VOID;
        }
        self.tiles[(y * self.width + x) as usize]
    }

    /// そのタイルが移動の固体か（壁・虚空・固体オブジェクト）。
    pub fn is_solid_at(&self, tx: i32, ty: i32) -> bool {
        is_solid_lobby_tile(self.tile_at(tx, ty)) || self.blocked.contains(&(tx, ty))
    }
}

/// 床タイル → ロビースプライト名（None はワールドの砂テクスチャで描く）。
pub fn lobby_floor_sprite(id: u8) -> Option<&'static str> {
    match id {
        L_WALL => Some("wall_stone"),
        L_MARBLE | L_PLAZA => Some("floor_marble"),
        L_RING => Some("carpet_red"),
        L_CARPET => Some("carpet_plain"),
        L_WOOD => Some("floor_wood"),
        L_SAND => None,
        L_DARK => Some("floor_marble_dark"),
        L_CHECK => Some("floor_check"),
        _ => None,
    }
}

/// スプライト未読込時の平色フォールバック。
pub fn lobby_floor_fallback(id: u8) -> &'static str {
    match id {
        L_WALL => "#5c6076",
        L_MARBLE => "#e4e2de",
        L_PLAZA => "#eceae6",
        L_RING | L_CARPET => "#922a34",
        L_WOOD => "#ac7c4e",
        L_SAND => "#ddd29a",
        L_DARK => "#434854",
        L_CHECK => "#cfd0d4",
        _ => "#888888",
    }
}

pub fn is_solid_lobby_tile(id: u8) -> bool {
    id == L_VOID || id == L_WALL
}

/// 座席スプライト（上に乗って座るため固体にしない）。
pub fn is_seat_sprite(sprite: &str) -> bool {
    matches!(sprite, "bench" | "chair" | "sofa")
}

/// 平置きオブジェクト（床の直後に描く）。
pub fn is_flat_lobby_sprite(sprite: &str) -> bool {
    matches!(sprite, "warp_pad" | "stairs" | "tapestry")
}

fn in_circle(cx: i32, cy: i32, r: i32, x: i32, y: i32) -> bool {
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy <= r * r
}

fn in_rect(x0: i32, y0: i32, x1: i32, y1: i32, x: i32, y: i32) -> bool {
    x >= x0 && x <= x1 && y >= y0 && y <= y1
}

fn dist2(cx: i32, cy: i32, x: i32, y: i32) -> i32 {
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy
}

// 図形定数（lobby.ts）。
const PLAZA: (i32, i32, i32) = (28, 24, 11);
const APSE: (i32, i32, i32) = (28, 10, 10);
const SMITH_CIRCLE: (i32, i32, i32) = (28, 39, 4);
/// 競馬場トラック楕円 (cx, cy, rx, ry, innerRx, innerRy)。
const RACETRACK: (i32, i32, i32, i32, i32, i32) = (93, 26, 29, 18, 24, 13);
const RACE_CORRIDOR: (i32, i32, i32, i32) = (54, 21, 59, 27);
const EXCHANGE_HALL: (i32, i32, i32, i32) = (36, 33, 54, 46);
const EXCHANGE_CORRIDOR: (i32, i32, i32, i32) = (44, 31, 46, 32);
const RACECOURSE: (i32, i32, i32, i32) = (60, 4, 125, 47);

fn ellipse_ratio(cx: i32, cy: i32, rx: i32, ry: i32, x: i32, y: i32) -> f64 {
    let dx = (x - cx) as f64 / rx as f64;
    let dy = (y - cy) as f64 / ry as f64;
    dx * dx + dy * dy
}

/// そのセルが競馬場のトラック（楕円の帯）の上か。
pub fn is_race_track_tile(x: i32, y: i32) -> bool {
    let (cx, cy, rx, ry, irx, iry) = RACETRACK;
    ellipse_ratio(cx, cy, rx, ry, x, y) <= 1.0 && ellipse_ratio(cx, cy, irx, iry, x, y) >= 1.0
}

/// そのセルがトラック内側のインフィールドか。
pub fn is_race_infield_tile(x: i32, y: i32) -> bool {
    let (cx, cy, _, _, irx, iry) = RACETRACK;
    ellipse_ratio(cx, cy, irx, iry, x, y) < 1.0
}

const INTERIOR_COURTYARDS: &[(i32, i32, i32, i32)] = &[
    (9, 8, 13, 11),
    (46, 8, 50, 11),
    (28, 53, 32, 57),
    (38, 58, 42, 62),
    (50, 52, 54, 56),
    (30, 74, 34, 79),
    (46, 75, 51, 80),
    (8, 76, 14, 83),
    (136, 16, 145, 18),
    (136, 34, 145, 36),
    (136, 19, 137, 24),
    (136, 28, 137, 33),
    (144, 19, 145, 24),
    (144, 28, 145, 33),
    (71, 56, 76, 61),
    (85, 67, 92, 74),
    (102, 76, 109, 82),
    (122, 56, 129, 64),
    (136, 70, 144, 78),
    (59, 80, 66, 85),
    (74, 80, 81, 86),
    (96, 54, 98, 61),
    (114, 76, 118, 83),
    (128, 70, 132, 74),
    (164, 14, 170, 20),
    (178, 25, 184, 32),
    (194, 11, 198, 23),
    (194, 32, 200, 41),
    (202, 4, 221, 7),
    (202, 8, 205, 11),
    (202, 15, 205, 22),
    (206, 20, 221, 22),
    (164, 56, 168, 60),
    (178, 56, 182, 60),
    (170, 72, 176, 77),
    (192, 46, 213, 49),
    (217, 46, 221, 49),
    (202, 50, 204, 62),
    (194, 63, 208, 66),
    (212, 63, 221, 66),
    (204, 77, 209, 85),
    (18, 97, 23, 102),
    (36, 107, 42, 112),
    (68, 106, 74, 112),
    (6, 116, 17, 119),
    (21, 116, 48, 119),
    (52, 116, 86, 119),
    (90, 116, 98, 119),
    (12, 123, 32, 126),
    (74, 123, 84, 126),
    (116, 102, 123, 108),
    (142, 104, 150, 110),
    (166, 106, 174, 114),
];

const SECRET_PASSAGE_RECTS: &[(i32, i32, i32, i32)] = &[
    (136, 25, 138, 27),
    (143, 25, 145, 27),
    (5, 29, 7, 34),
    (18, 37, 23, 39),
    (201, 12, 207, 14),
    (214, 46, 216, 50),
    (209, 62, 211, 67),
    (18, 115, 20, 120),
    (49, 115, 51, 120),
    (87, 115, 89, 120),
    (6, 120, 40, 132),
    (69, 120, 98, 132),
];

/// 秘密部屋（bounds, 名前）。発見トーストは次バッチ、地区名表示に使う。
/// 矩形（x0, y0, x1, y1）。
type Rect4 = (i32, i32, i32, i32);

const SECRET_ROOMS: &[(Rect4, &str)] = &[
    ((138, 19, 143, 33), "東回廊の秘宝金庫室"),
    ((3, 33, 19, 44), "星読みの隠れプラネタリウム"),
    ((206, 8, 220, 19), "妖精の森の隠れ祠"),
    ((205, 49, 220, 62), "館長と王家の秘密書庫"),
    ((41, 120, 68, 132), "怪盗と支配人の隠し金庫室"),
    (
        (196, 108, 221, 133),
        "地下VIP秘密クラブ（星屑の隠れラウンジ）",
    ),
];

pub fn lobby_secret_room_at(x: i32, y: i32) -> Option<&'static str> {
    for ((x0, y0, x1, y1), name) in SECRET_ROOMS {
        if in_rect(*x0, *y0, *x1, *y1, x, y) {
            return Some(name);
        }
    }
    None
}

pub fn is_secret_passage_tile(x: f64, y: f64) -> bool {
    let (tx, ty) = (x.floor() as i32, y.floor() as i32);
    SECRET_PASSAGE_RECTS
        .iter()
        .any(|(x0, y0, x1, y1)| in_rect(*x0, *y0, *x1, *y1, tx, ty))
}

/// そのセルがロビーの外形（図形の和集合）に含まれるか。
pub fn in_lobby_shape(x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= LOBBY_W || y >= LOBBY_H {
        return false;
    }
    // ショップ翼2階: ギルドショップ（別領域のサブエリア）。
    if in_rect(2, 48, 19, 63, x, y) {
        return true;
    }
    if in_rect(0, 46, 21, 66, x, y) {
        return false;
    }
    // 秘密部屋6は周囲 VOID で完全分離。
    if in_rect(196, 108, 221, 133, x, y) {
        return true;
    }
    if in_rect(193, 105, 223, 135, x, y) {
        return false;
    }
    for (x0, y0, x1, y1) in INTERIOR_COURTYARDS {
        if in_rect(*x0, *y0, *x1, *y1, x, y) {
            return false;
        }
    }
    if y <= APSE.1 && in_circle(APSE.0, APSE.1, APSE.2, x, y) {
        return true;
    }
    if in_rect(26, 8, 30, 15, x, y) {
        return true;
    }
    if in_circle(PLAZA.0, PLAZA.1, PLAZA.2, x, y) {
        return true;
    }
    if in_rect(2, 18, 19, 30, x, y) {
        return true;
    }
    if in_rect(37, 18, 53, 30, x, y) {
        return true;
    }
    if in_rect(24, 34, 32, 41, x, y) {
        return true;
    }
    if in_circle(SMITH_CIRCLE.0, SMITH_CIRCLE.1, SMITH_CIRCLE.2, x, y) {
        return true;
    }
    if in_rect(
        EXCHANGE_HALL.0,
        EXCHANGE_HALL.1,
        EXCHANGE_HALL.2,
        EXCHANGE_HALL.3,
        x,
        y,
    ) {
        return true;
    }
    if in_rect(
        EXCHANGE_CORRIDOR.0,
        EXCHANGE_CORRIDOR.1,
        EXCHANGE_CORRIDOR.2,
        EXCHANGE_CORRIDOR.3,
        x,
        y,
    ) {
        return true;
    }
    if in_rect(
        RACE_CORRIDOR.0,
        RACE_CORRIDOR.1,
        RACE_CORRIDOR.2,
        RACE_CORRIDOR.3,
        x,
        y,
    ) {
        return true;
    }
    if in_rect(RACECOURSE.0, RACECOURSE.1, RACECOURSE.2, RACECOURSE.3, x, y) {
        return true;
    }
    if in_rect(2, 4, 22, 16, x, y) {
        return true;
    }
    if in_rect(6, 15, 8, 19, x, y) {
        return true;
    }
    if in_rect(14, 15, 17, 19, x, y) {
        return true;
    }
    if in_rect(20, 10, 24, 14, x, y) {
        return true;
    }
    if in_rect(39, 4, 58, 16, x, y) {
        return true;
    }
    if in_rect(34, 10, 40, 14, x, y) {
        return true;
    }
    if in_rect(43, 15, 46, 19, x, y) {
        return true;
    }
    if in_rect(57, 7, 61, 11, x, y) {
        return true;
    }
    if in_rect(22, 36, 25, 49, x, y) {
        return true;
    }
    if in_rect(31, 36, 34, 49, x, y) {
        return true;
    }
    if in_rect(45, 45, 49, 49, x, y) {
        return true;
    }
    if in_rect(3, 33, 19, 44, x, y) {
        return true;
    }
    if in_rect(5, 29, 7, 34, x, y) {
        return true;
    }
    if in_rect(18, 37, 23, 39, x, y) {
        return true;
    }
    if in_rect(22, 48, 59, 69, x, y) {
        return true;
    }
    if in_rect(22, 68, 59, 90, x, y) {
        return true;
    }
    if in_rect(2, 70, 23, 90, x, y) {
        return true;
    }
    if in_rect(127, 6, 154, 47, x, y) {
        return true;
    }
    if in_rect(124, 12, 128, 16, x, y) {
        return true;
    }
    if in_rect(124, 34, 128, 38, x, y) {
        return true;
    }
    if in_rect(59, 49, 154, 90, x, y) {
        return true;
    }
    if in_rect(65, 46, 70, 50, x, y) {
        return true;
    }
    if in_rect(110, 46, 114, 50, x, y) {
        return true;
    }
    if in_rect(132, 46, 136, 50, x, y) {
        return true;
    }
    if in_rect(147, 46, 151, 50, x, y) {
        return true;
    }
    if in_rect(153, 11, 157, 14, x, y) {
        return true;
    }
    if in_rect(153, 35, 157, 38, x, y) {
        return true;
    }
    if in_rect(153, 54, 157, 57, x, y) {
        return true;
    }
    if in_rect(153, 81, 157, 84, x, y) {
        return true;
    }
    if in_rect(156, 4, 221, 47, x, y) {
        return true;
    }
    if in_rect(160, 46, 165, 50, x, y) {
        return true;
    }
    if in_rect(182, 46, 187, 50, x, y) {
        return true;
    }
    if in_rect(156, 48, 191, 91, x, y) {
        return true;
    }
    if in_rect(192, 48, 221, 101, x, y) {
        return true;
    }
    if in_rect(190, 70, 194, 74, x, y) {
        return true;
    }
    if in_rect(190, 84, 194, 88, x, y) {
        return true;
    }
    if in_rect(22, 89, 25, 95, x, y) {
        return true;
    }
    if in_rect(55, 89, 58, 95, x, y) {
        return true;
    }
    if in_rect(94, 89, 98, 95, x, y) {
        return true;
    }
    if in_rect(121, 89, 124, 95, x, y) {
        return true;
    }
    if in_rect(146, 89, 150, 95, x, y) {
        return true;
    }
    if in_rect(171, 89, 176, 95, x, y) {
        return true;
    }
    if in_rect(4, 93, 100, 133, x, y) {
        return true;
    }
    if in_rect(101, 93, 191, 133, x, y) {
        return true;
    }
    if in_rect(189, 95, 194, 99, x, y) {
        return true;
    }
    false
}

/// ゾーンごとの床種（境界壁は構築時に上書きする）。
fn lobby_floor_at(x: i32, y: i32) -> u8 {
    let mut floor = L_MARBLE;
    if y <= APSE.1 && in_circle(APSE.0, APSE.1, APSE.2, x, y) {
        floor = if dist2(APSE.0, APSE.1, x, y) <= 49 {
            L_SAND
        } else {
            L_MARBLE
        };
    }
    if in_rect(2, 4, 22, 16, x, y) {
        floor = if y >= 13 { L_CHECK } else { L_WOOD };
    }
    if in_rect(39, 4, 58, 16, x, y) {
        floor = if x >= 52 { L_CHECK } else { L_DARK };
        if y <= 6 {
            floor = L_MARBLE;
        }
    }
    if in_rect(37, 18, 53, 30, x, y) {
        floor = L_CARPET;
    }
    if in_rect(2, 18, 19, 30, x, y) {
        floor = L_WOOD;
    }
    if in_rect(24, 34, 32, 41, x, y)
        || in_circle(SMITH_CIRCLE.0, SMITH_CIRCLE.1, SMITH_CIRCLE.2, x, y)
    {
        floor = L_DARK;
    }
    if in_rect(22, 36, 25, 49, x, y) || in_rect(31, 36, 34, 49, x, y) {
        floor = L_DARK;
    }
    if in_rect(2, 48, 19, 63, x, y) {
        floor = L_CHECK;
    }
    if in_rect(3, 33, 19, 44, x, y) || in_rect(5, 29, 7, 34, x, y) || in_rect(18, 37, 23, 39, x, y)
    {
        floor = if in_rect(8, 36, 14, 40, x, y) {
            L_RING
        } else {
            L_DARK
        };
    }
    if in_rect(22, 48, 59, 69, x, y) {
        floor = if (x + y) % 8 <= 1 { L_WOOD } else { L_PLAZA };
        if in_rect(42, 52, 48, 58, x, y) {
            floor = L_RING;
        }
    }
    if in_rect(22, 68, 59, 90, x, y) {
        floor = if in_rect(36, 81, 45, 89, x, y) {
            L_CHECK
        } else {
            L_WOOD
        };
    }
    if in_rect(2, 70, 23, 90, x, y) {
        floor = if y >= 84 { L_CHECK } else { L_WOOD };
        if in_rect(7, 74, 16, 85, x, y) && !in_rect(8, 76, 14, 83, x, y) {
            floor = L_SAND;
        }
    }
    if in_rect(
        RACE_CORRIDOR.0,
        RACE_CORRIDOR.1,
        RACE_CORRIDOR.2,
        RACE_CORRIDOR.3,
        x,
        y,
    ) {
        floor = L_CARPET;
    }
    if in_rect(RACECOURSE.0, RACECOURSE.1, RACECOURSE.2, RACECOURSE.3, x, y) {
        floor = L_MARBLE;
        if is_race_infield_tile(x, y) {
            floor = L_PLAZA;
        } else if is_race_track_tile(x, y) {
            floor = L_SAND;
        }
        if is_race_infield_tile(x, y)
            && in_rect(83, 23, 99, 29, x, y)
            && !in_rect(91, 24, 95, 28, x, y)
        {
            floor = L_CARPET;
        } else if !is_race_infield_tile(x, y) && !is_race_track_tile(x, y) {
            if x <= 70 && y <= 14 {
                floor = L_WOOD;
            } else if x >= 115 && y <= 14 {
                floor = L_CARPET;
            }
        }
    }
    if in_rect(127, 6, 154, 47, x, y) {
        floor = if x >= 147 { L_WOOD } else { L_MARBLE };
        if y <= 14 {
            floor = L_CARPET;
        }
        if in_rect(136, 19, 145, 33, x, y) {
            floor = if in_rect(139, 24, 142, 28, x, y) {
                L_RING
            } else {
                L_DARK
            };
        }
    }
    if in_rect(59, 49, 154, 90, x, y) {
        if x <= 96 {
            floor = if in_rect(78, 56, 84, 62, x, y) {
                L_RING
            } else {
                L_PLAZA
            };
        } else if x <= 120 {
            floor = L_CHECK;
        } else {
            floor = if y >= 79 { L_WOOD } else { L_CARPET };
            if in_rect(131, 79, 137, 85, x, y) {
                floor = L_RING;
            }
        }
    }
    if in_rect(156, 4, 221, 47, x, y) {
        floor = if (x + y) % 6 == 0 { L_PLAZA } else { L_CHECK };
        if in_rect(158, 6, 188, 12, x, y) {
            floor = L_WOOD;
        }
        if in_rect(186, 23, 219, 46, x, y) {
            floor = L_PLAZA;
        }
        if in_rect(206, 8, 220, 19, x, y) {
            floor = L_SAND;
        }
    }
    if in_rect(156, 48, 191, 91, x, y) {
        floor = L_MARBLE;
        if in_rect(169, 61, 178, 69, x, y) {
            floor = L_RING;
        }
        if x <= 162 || x >= 184 {
            floor = L_CARPET;
        }
    }
    if in_rect(192, 48, 221, 101, x, y) {
        floor = if in_rect(205, 49, 220, 62, x, y) {
            L_DARK
        } else {
            L_PLAZA
        };
        if in_rect(202, 75, 211, 87, x, y) {
            floor = L_MARBLE;
        }
    }
    if in_rect(4, 93, 100, 133, x, y) {
        floor = if y >= 117 { L_DARK } else { L_CHECK };
        if in_rect(44, 96, 53, 106, x, y) {
            floor = L_RING;
        }
        if in_rect(43, 121, 66, 130, x, y) {
            floor = L_CARPET;
        }
    }
    if in_rect(101, 93, 191, 133, x, y) {
        floor = L_CARPET;
        if in_rect(126, 98, 140, 126, x, y) {
            floor = L_DARK;
        }
        if in_rect(154, 98, 164, 110, x, y) {
            floor = L_RING;
        }
        if in_rect(172, 98, 186, 114, x, y) {
            floor = L_MARBLE;
        }
    }
    if in_rect(196, 108, 221, 133, x, y) {
        floor = if in_rect(203, 113, 216, 125, x, y) {
            L_RING
        } else {
            L_CARPET
        };
    }
    if in_circle(PLAZA.0, PLAZA.1, PLAZA.2, x, y) {
        floor = if dist2(PLAZA.0, PLAZA.1, x, y) <= 100 {
            L_PLAZA
        } else {
            L_RING
        };
    }
    if in_rect(
        EXCHANGE_HALL.0,
        EXCHANGE_HALL.1,
        EXCHANGE_HALL.2,
        EXCHANGE_HALL.3,
        x,
        y,
    ) {
        floor = L_CHECK;
    }
    if in_rect(
        EXCHANGE_CORRIDOR.0,
        EXCHANGE_CORRIDOR.1,
        EXCHANGE_CORRIDOR.2,
        EXCHANGE_CORRIDOR.3,
        x,
        y,
    ) {
        floor = L_CHECK;
    }
    if in_rect(45, 45, 49, 49, x, y) {
        floor = L_CHECK;
    }
    floor
}

/// ロビーの地区名（ステータス表示用、lobbyDistrictAt）。
pub fn lobby_district_at(x: f64, y: f64) -> String {
    let (tx, ty) = (x.floor() as i32, y.floor() as i32);
    if let Some(name) = lobby_secret_room_at(tx, ty) {
        return format!("秘密部屋：{name}");
    }
    if is_secret_passage_tile(x, y) {
        return "秘密の隠し通路".to_string();
    }
    if tx <= 21 && (46..=66).contains(&ty) {
        return "ギルドモール（擬似2F）".to_string();
    }
    if in_rect(20, 0, 36, 14, tx, ty) {
        return "コロッセオ闘技場".to_string();
    }
    if in_rect(2, 4, 22, 16, tx, ty) {
        return "北西・グルメ夜市通り".to_string();
    }
    if in_rect(2, 17, 19, 31, tx, ty) {
        return "グランドバザール".to_string();
    }
    if in_rect(38, 4, 58, 16, tx, ty) {
        return "金融・取引街".to_string();
    }
    if in_rect(37, 17, 54, 31, tx, ty) {
        return "モンテカルロ・カジノ".to_string();
    }
    if in_rect(
        EXCHANGE_HALL.0,
        EXCHANGE_HALL.1,
        EXCHANGE_HALL.2,
        EXCHANGE_HALL.3,
        tx,
        ty,
    ) {
        return "金融・取引街".to_string();
    }
    if in_rect(22, 34, 36, 48, tx, ty) {
        return "スチーム鍛冶街".to_string();
    }
    if in_rect(60, 4, 125, 47, tx, ty) {
        return if is_race_infield_tile(tx, ty) {
            "競馬場インフィールド庭園".to_string()
        } else {
            "グランド競馬場".to_string()
        };
    }
    if in_rect(22, 48, 59, 69, tx, ty) {
        return "エメラルド迷宮庭園".to_string();
    }
    if in_rect(2, 68, 59, 90, tx, ty) {
        return "ハーバー祭り小路".to_string();
    }
    if in_rect(126, 6, 154, 48, tx, ty) {
        return "東回廊リゾート".to_string();
    }
    if in_rect(59, 49, 96, 90, tx, ty) {
        return "ロイヤル迷宮庭園".to_string();
    }
    if in_rect(97, 49, 120, 90, tx, ty) {
        return "南東・商業ギルド街".to_string();
    }
    if in_rect(121, 49, 154, 90, tx, ty) {
        return "サンセット城・屋外劇場".to_string();
    }
    if in_rect(155, 4, 222, 48, tx, ty) {
        return "ワンダーランド遊園地＆縁日通り".to_string();
    }
    if in_rect(155, 48, 191, 91, tx, ty) {
        return "デパート中央アトリウム・総合案内".to_string();
    }
    if in_rect(191, 48, 222, 102, tx, ty) {
        return "アクアリウム＆クリスタル迷宮館".to_string();
    }
    if in_rect(4, 92, 100, 134, tx, ty) {
        return "地下商店街・デパート大迷宮モール".to_string();
    }
    if in_rect(101, 92, 194, 134, tx, ty) {
        return "スターライト展望モール＆シアターテラス".to_string();
    }
    "中央噴水広場".to_string()
}

fn build_interior(
    w: i32,
    h: i32,
    shape: impl Fn(i32, i32) -> bool,
    floor: impl Fn(i32, i32) -> u8,
    objects: &[LobbyObj],
    npcs: Vec<(i32, i32)>,
) -> InteriorData {
    let mut tiles = vec![L_VOID; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            if !shape(x, y) {
                continue;
            }
            let boundary =
                !shape(x - 1, y) || !shape(x + 1, y) || !shape(x, y - 1) || !shape(x, y + 1);
            tiles[(y * w + x) as usize] = if boundary { L_WALL } else { floor(x, y) };
        }
    }
    let mut blocked = HashSet::new();
    for o in objects {
        if !o.solid || is_seat_sprite(o.sprite) {
            continue;
        }
        for dy in 0..o.h {
            for dx in 0..o.w {
                blocked.insert((o.x + dx, o.y + dy));
            }
        }
    }
    InteriorData {
        width: w,
        height: h,
        tiles,
        objects: objects.to_vec(),
        npcs,
        blocked,
    }
}

/// ロビー 1F 全体を構築する（決定的）。
pub fn build_lobby() -> InteriorData {
    build_interior(
        LOBBY_W,
        LOBBY_H,
        in_lobby_shape,
        lobby_floor_at,
        LOBBY_OBJECTS,
        crate::wb_lobby_data::LOBBY_NPCS.to_vec(),
    )
}

// ---------------------------------------------------------------- 2F / 3F

const L2_CIRCLE: (i32, i32, i32) = (20, 14, 8);
const L3_CIRCLE: (i32, i32, i32) = (16, 13, 9);

pub fn in_lobby2_shape(x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= LOBBY2_W || y >= LOBBY2_H {
        return false;
    }
    if in_circle(L2_CIRCLE.0, L2_CIRCLE.1, L2_CIRCLE.2, x, y) {
        return true;
    }
    if in_rect(2, 9, 12, 19, x, y) {
        return true;
    }
    if in_rect(28, 9, 38, 19, x, y) {
        return true;
    }
    if in_rect(17, 3, 23, 7, x, y) {
        return true;
    }
    if in_rect(17, 21, 23, 25, x, y) {
        return true;
    }
    false
}

fn lobby2_floor_at(x: i32, y: i32) -> u8 {
    let mut floor = L_MARBLE;
    if in_rect(2, 9, 12, 19, x, y) || in_rect(28, 9, 38, 19, x, y) {
        floor = L_WOOD;
    }
    if in_circle(L2_CIRCLE.0, L2_CIRCLE.1, L2_CIRCLE.2, x, y) {
        floor = L_CARPET;
    }
    floor
}

pub fn build_lobby2() -> InteriorData {
    build_interior(
        LOBBY2_W,
        LOBBY2_H,
        in_lobby2_shape,
        lobby2_floor_at,
        LOBBY2_OBJECTS,
        Vec::new(),
    )
}

pub fn in_lobby3_shape(x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= LOBBY3_W || y >= LOBBY3_H {
        return false;
    }
    if in_circle(L3_CIRCLE.0, L3_CIRCLE.1, L3_CIRCLE.2, x, y) {
        return true;
    }
    if in_rect(10, 2, 22, 5, x, y) {
        return true;
    }
    false
}

fn lobby3_floor_at(x: i32, y: i32) -> u8 {
    let mut floor = L_MARBLE;
    if in_rect(10, 2, 22, 5, x, y) {
        floor = L_WOOD;
    }
    if in_circle(L3_CIRCLE.0, L3_CIRCLE.1, L3_CIRCLE.2, x, y) {
        floor = if dist2(L3_CIRCLE.0, L3_CIRCLE.1, x, y) <= 16 {
            L_PLAZA
        } else {
            L_MARBLE
        };
    }
    floor
}

pub fn build_lobby3() -> InteriorData {
    build_interior(
        LOBBY3_W,
        LOBBY3_H,
        in_lobby3_shape,
        lobby3_floor_at,
        LOBBY3_OBJECTS,
        Vec::new(),
    )
}

// ---------------------------------------------------------------- テント

/// テントの段階（w, h, 次段価格）。
pub const TENT_TIERS: &[(i32, i32, i64)] = &[(13, 10, 0), (17, 13, 3000), (22, 17, 10000)];
pub const TENT_MAX_TIER: i32 = 2;

pub fn tent_tier_of(raw: i64) -> i32 {
    raw.clamp(0, TENT_MAX_TIER as i64) as i32
}

/// 出入口タイル（南壁の中央。踏むとワールドへ戻る）。
pub fn tent_exit_for(tier: i32) -> (i32, i32) {
    let (w, h, _) = TENT_TIERS[tent_tier_of(tier as i64) as usize];
    (w / 2, h - 1)
}

/// 入室直後の位置（出入口の内側）。
pub fn tent_entry_for(tier: i32) -> (f64, f64) {
    let (x, y) = tent_exit_for(tier);
    (x as f64 + 0.5, y as f64 - 0.5)
}

fn tent_objects_for(tier: i32) -> Vec<LobbyObj> {
    let (w, h, _) = TENT_TIERS[tent_tier_of(tier as i64) as usize];
    let exit = tent_exit_for(tier);
    let obj = |sprite: &'static str, x: i32, y: i32, solid: bool, station: Option<&'static str>| {
        LobbyObj {
            sprite,
            x,
            y,
            w: 1,
            h: 1,
            solid,
            secret: false,
            station,
            genre: None,
            arcade: None,
        }
    };
    vec![
        obj("furnace", 1, 1, true, Some("smith")),
        obj("anvil", 2, 1, true, Some("smith")),
        obj("lamp", w - 2, 1, true, None),
        obj("bookshelf", w - 3, 1, true, None),
        obj("crate", 1, h - 2, true, None),
        obj("barrel", 2, h - 2, true, None),
        obj("sofa", w - 2, h - 2, true, None),
        obj("workbench", exit.0 + 1, h - 2, true, Some("smith")),
        obj("warp_pad", exit.0, exit.1, false, None),
    ]
}

/// テント内装を構築する（決定的）。
pub fn build_tent(tier: i32) -> InteriorData {
    let t = tent_tier_of(tier as i64);
    let (w, h, _) = TENT_TIERS[t as usize];
    let exit = tent_exit_for(t);
    let objects = tent_objects_for(t);
    let mut tiles = vec![L_VOID; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let border = x == 0 || y == 0 || x == w - 1 || y == h - 1;
            let door = x == exit.0 && y == exit.1;
            tiles[(y * w + x) as usize] = if border && !door { L_WALL } else { L_WOOD };
        }
    }
    let mut blocked = HashSet::new();
    for o in &objects {
        if !o.solid || is_seat_sprite(o.sprite) {
            continue;
        }
        for dy in 0..o.h {
            for dx in 0..o.w {
                blocked.insert((o.x + dx, o.y + dy));
            }
        }
    }
    InteriorData {
        width: w,
        height: h,
        tiles,
        objects,
        npcs: Vec::new(),
        blocked,
    }
}

// ---------------------------------------------------------------- 階段・階層遷移

/// ロビー入場地点（ワープパッドの北、広場側）。
pub const LOBBY_ENTRY: (f64, f64) = (28.5, 32.5);
/// ロビーのワープパッド（タイル座標）。
pub const LOBBY_WARP_PAD: (i32, i32) = (28, 34);
/// 1F の階段タイル（踏むと擬似2Fへ）。
pub const LOBBY_STAIRS_UP: &[(i32, i32)] = &[(17, 29), (18, 29)];
/// 擬似2F の階段タイル（踏むと 1F へ）。
pub const LOBBY_STAIRS_DOWN: &[(i32, i32)] = &[(17, 62), (18, 62)];
pub const LOBBY_UP_LANDING: (f64, f64) = (17.5, 60.5);
pub const LOBBY_DOWN_LANDING: (f64, f64) = (17.5, 27.5);
/// 本物の 2F への階段タイル（1F 側）。
pub const LOBBY_STAIRS_2F: &[(i32, i32)] = &[(17, 50), (18, 50)];
pub const LOBBY_2F_LANDING: (f64, f64) = (17.5, 51.5);
/// 秘密部屋6への隠し階段。
pub const LOBBY_SECRET_STAIRS_IN: &[(i32, i32)] = &[(187, 127), (188, 127)];
pub const LOBBY_SECRET_STAIRS_OUT: &[(i32, i32)] = &[(199, 130), (200, 130)];
pub const LOBBY_SECRET_IN_LANDING: (f64, f64) = (199.5, 128.5);
pub const LOBBY_SECRET_OUT_LANDING: (f64, f64) = (187.5, 125.5);
/// 2F の入場地点。
pub const LOBBY2_ENTRY: (f64, f64) = (19.5, 6.5);
pub const LOBBY2_STAIRS_DOWN: &[(i32, i32)] = &[(19, 4), (20, 4)];
pub const LOBBY2_STAIRS_UP: &[(i32, i32)] = &[(19, 24), (20, 24)];
#[allow(dead_code)]
pub const LOBBY2_UP_LANDING: (f64, f64) = (19.5, 22.5);
/// 3F の入場地点。
pub const LOBBY3_ENTRY: (f64, f64) = (15.5, 5.5);
pub const LOBBY3_STAIRS_DOWN: &[(i32, i32)] = &[(15, 3), (16, 3)];
pub const LOBBY3_DOWN_LANDING: (f64, f64) = (19.5, 22.5);

/// 階層名（ステータス表示用）。
pub fn floor_label(space: &str) -> Option<&'static str> {
    match space {
        "lobby" => Some("ロビー"),
        "lobby2" => Some("ロビー 2F"),
        "lobby3" => Some("ロビー 3F"),
        _ => None,
    }
}

/// 階段タイルでの階層遷移（lobby-floors.ts の floorWarpAt）。
/// 戻り値は (遷移先空間, 着地 x, 着地 y)。
pub fn floor_warp_at(space: &str, tx: i32, ty: i32) -> Option<(&'static str, f64, f64)> {
    let at = |list: &[(i32, i32)]| list.contains(&(tx, ty));
    match space {
        "lobby" if at(LOBBY_STAIRS_2F) => Some(("lobby2", LOBBY2_ENTRY.0, LOBBY2_ENTRY.1)),
        "lobby2" if at(LOBBY2_STAIRS_DOWN) => {
            Some(("lobby", LOBBY_2F_LANDING.0, LOBBY_2F_LANDING.1))
        }
        "lobby2" if at(LOBBY2_STAIRS_UP) => Some(("lobby3", LOBBY3_ENTRY.0, LOBBY3_ENTRY.1)),
        "lobby3" if at(LOBBY3_STAIRS_DOWN) => {
            Some(("lobby2", LOBBY3_DOWN_LANDING.0, LOBBY3_DOWN_LANDING.1))
        }
        _ => None,
    }
}

// ---------------------------------------------------------------- ステーション

fn station_match_tier(o: &LobbyObj, tx: i32, ty: i32) -> i32 {
    let in_x = tx >= o.x && tx < o.x + o.w;
    let in_y = ty >= o.y && ty < o.y + o.h;
    if in_x && (ty == o.y - 1 || ty == o.y + o.h) {
        return 1;
    }
    if in_y && (tx == o.x - 1 || tx == o.x + o.w) {
        return 1;
    }
    if tx >= o.x - 1 && tx <= o.x + o.w && ty >= o.y - 1 && ty <= o.y + o.h {
        return 2;
    }
    0
}

/// プレイヤーのタイルに隣接するステーション。無ければ None。
pub fn station_near(objects: &[LobbyObj], tx: i32, ty: i32) -> Option<&'static str> {
    let mut diagonal: Option<&'static str> = None;
    for o in objects {
        let Some(station) = o.station else { continue };
        match station_match_tier(o, tx, ty) {
            1 => return Some(station),
            2 if diagonal.is_none() => diagonal = Some(station),
            _ => {}
        }
    }
    diagonal
}

/// 隣接する店の品目ジャンル。
pub fn station_genre_near(objects: &[LobbyObj], tx: i32, ty: i32) -> Option<&'static str> {
    let mut diagonal: Option<&'static str> = None;
    for o in objects {
        if o.station != Some("shop") {
            continue;
        }
        let Some(genre) = o.genre else { continue };
        match station_match_tier(o, tx, ty) {
            1 => return Some(genre),
            2 if diagonal.is_none() => diagonal = Some(genre),
            _ => {}
        }
    }
    diagonal
}

/// 隣接するアーケード筐体のゲーム ID。
pub fn station_arcade_near(objects: &[LobbyObj], tx: i32, ty: i32) -> Option<&'static str> {
    let mut diagonal: Option<&'static str> = None;
    for o in objects {
        if o.station != Some("arcade") {
            continue;
        }
        let Some(arcade) = o.arcade else { continue };
        match station_match_tier(o, tx, ty) {
            1 => return Some(arcade),
            2 if diagonal.is_none() => diagonal = Some(arcade),
            _ => {}
        }
    }
    diagonal
}

/// タイル列の FNV-1a 32bit チェックサム（原本オラクルとの照合用）。
#[allow(dead_code)]
pub fn tile_checksum(tiles: &[u8]) -> u32 {
    let mut h: u32 = 0x811c9dc5;
    for b in tiles {
        h ^= *b as u32;
        h = h.wrapping_mul(0x01000193);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lobby_matches_oracle() {
        // 原本 TS を Node で実行した値（dump.mjs）。
        let d = build_lobby();
        assert_eq!(tile_checksum(&d.tiles), 3641989067);
        assert_eq!(d.blocked.len(), 1017);
        assert_eq!(d.objects.len(), 1186);
        assert_eq!(d.npcs.len(), 34);
    }

    #[test]
    fn lobby2_matches_oracle() {
        let d = build_lobby2();
        assert_eq!(tile_checksum(&d.tiles), 1630584348);
        assert_eq!(d.blocked.len(), 32);
        assert_eq!(d.objects.len(), 49);
    }

    #[test]
    fn lobby3_matches_oracle() {
        let d = build_lobby3();
        assert_eq!(tile_checksum(&d.tiles), 347300630);
        assert_eq!(d.blocked.len(), 27);
        assert_eq!(d.objects.len(), 35);
    }

    #[test]
    fn tent_matches_oracle() {
        let want = [4040993566u32, 2018678340, 3992521670];
        for tier in 0..3 {
            let d = build_tent(tier);
            assert_eq!(tile_checksum(&d.tiles), want[tier as usize], "tier {tier}");
            assert_eq!(d.blocked.len(), 7);
        }
        assert_eq!(tent_exit_for(0), (6, 9));
        assert_eq!(tent_entry_for(0), (6.5, 8.5));
        assert_eq!(tent_exit_for(2), (11, 16));
    }

    #[test]
    fn floor_warp_table() {
        assert_eq!(floor_warp_at("lobby", 17, 50), Some(("lobby2", 19.5, 6.5)));
        assert_eq!(floor_warp_at("lobby2", 20, 4), Some(("lobby", 17.5, 51.5)));
        assert_eq!(floor_warp_at("lobby2", 19, 24), Some(("lobby3", 15.5, 5.5)));
        assert_eq!(floor_warp_at("lobby3", 16, 3), Some(("lobby2", 19.5, 22.5)));
        assert_eq!(floor_warp_at("lobby", 0, 0), None);
        assert_eq!(floor_warp_at("world", 17, 50), None);
    }

    #[test]
    fn station_near_finds_smith_in_tent() {
        let d = build_tent(0);
        // 作業台 (7,8) の南隣 (7,9) は出口タイルだが、判定はタイル単位。
        // かまど (1,1) の正面 (1,2)。
        assert_eq!(station_near(&d.objects, 1, 2), Some("smith"));
        assert_eq!(station_near(&d.objects, 10, 5), None);
    }

    #[test]
    fn district_names() {
        assert_eq!(lobby_district_at(28.5, 24.5), "中央噴水広場");
        assert_eq!(
            lobby_district_at(11.5, 39.5),
            "秘密部屋：星読みの隠れプラネタリウム"
        );
        assert_eq!(lobby_district_at(45.5, 24.5), "モンテカルロ・カジノ");
    }
}
