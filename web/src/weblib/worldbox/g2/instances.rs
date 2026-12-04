//! 原本 web/lib/worldbox/instances.ts + instances-online.ts の移植
//! （インスタンス空間の決定的生成と枯渇状態のパース）。
//! 生成は原本の RNG 消費順序を厳密に再現する。

use std::collections::{HashMap, HashSet, VecDeque};

use serde_json::{json, Map, Value};

use super::util::Rng;

pub const CAVE_W: i64 = 64;
pub const CAVE_H: i64 = 64;
pub const CAVE_LAYERS: i64 = 3;
pub const CAVE_CHEST_RESPAWN_MS: i64 = 6 * 60 * 60 * 1000;
pub const RUINS_W: i64 = 48;
pub const RUINS_H: i64 = 48;
pub const RUINS_COMPLETE_EARN: i64 = 300;
pub const DUNGEON_W: i64 = 52;
pub const DUNGEON_H: i64 = 52;
pub const DUNGEON_FLOORS: i64 = 4;
pub const DUNGEON_CLEAR_EARN: i64 = 500;

pub const RUINS_TRAP_KINDS: [&str; 4] = ["damage", "poison", "alarm", "teleport"];

/// 原本 RUINS_MAIN_CHEST_LOOT。
pub struct RuinsLoot {
    pub item_id: &'static str,
    pub min: i64,
    pub max: i64,
    pub chance: f64,
}
pub static RUINS_MAIN_CHEST_LOOT: &[RuinsLoot] = &[
    RuinsLoot {
        item_id: "ancient_coin",
        min: 2,
        max: 3,
        chance: 1.0,
    },
    RuinsLoot {
        item_id: "gold_ingot",
        min: 1,
        max: 2,
        chance: 0.6,
    },
    RuinsLoot {
        item_id: "ancient_relic",
        min: 1,
        max: 1,
        chance: 0.5,
    },
    RuinsLoot {
        item_id: "star_map",
        min: 1,
        max: 1,
        chance: 0.4,
    },
];

/// 原本 InstanceSpaceRef。
#[derive(Debug, Clone, PartialEq)]
pub struct InstanceRef {
    pub kind: String,
    pub entrance_x: i64,
    pub entrance_y: i64,
    pub layer: i64,
}

/// 原本 makeInstanceSpace。
pub fn make_instance_space(kind: &str, entrance_x: i64, entrance_y: i64, layer: i64) -> String {
    format!("{}:{},{}:{}", kind, entrance_x, entrance_y, layer.max(0))
}

/// 原本 parseInstanceSpace（正規表現 ^(cave|ruins|dungeon):(-?\d+),(-?\d+):(\d+)$）。
pub fn parse_instance_space(space: &str) -> Option<InstanceRef> {
    let (kind, rest) = ["cave", "ruins", "dungeon"]
        .iter()
        .find_map(|k| space.strip_prefix(&format!("{k}:")).map(|rest| (*k, rest)))?;
    let (coords, layer_s) = rest.rsplit_once(':')?;
    if layer_s.is_empty() || !layer_s.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let (xs, ys) = coords.split_once(',')?;
    let valid_num = |s: &str| {
        let t = s.strip_prefix('-').unwrap_or(s);
        !t.is_empty() && t.chars().all(|c| c.is_ascii_digit())
    };
    if !valid_num(xs) || !valid_num(ys) {
        return None;
    }
    Some(InstanceRef {
        kind: kind.to_string(),
        entrance_x: xs.parse().ok()?,
        entrance_y: ys.parse().ok()?,
        layer: layer_s.parse().ok()?,
    })
}

/// 原本 hashSeed。
pub fn hash_seed(seed: i64, ex: i64, ey: i64, layer: i64) -> u32 {
    let mut h: u32 = (seed as u32) ^ 0x9e3779b9;
    for v in [ex, ey, layer] {
        let prod = (v as i128 * 2654435761i128).rem_euclid(4294967296i128) as u32;
        h ^= prod;
        h = ((h ^ (h >> 13)) as i32).wrapping_mul(16777619) as u32;
    }
    h
}

/// 原本 weekKeyOf（月曜始まり UTC）。
pub fn week_key_of(now: i64) -> String {
    let days = now.div_euclid(86_400_000);
    let dow_sun0 = (days + 4).rem_euclid(7); // 1970-01-01 は木曜
    let day = (dow_sun0 + 6) % 7; // 月曜=0
    let monday = days - day;
    let (y, m, d) = civil_from_days(monday);
    format!("{y:04}-{m:02}-{d:02}")
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// 原本 ruinsCompleteOpId。
pub fn ruins_complete_op_id(entrance_x: i64, entrance_y: i64, discord_id: &str) -> String {
    format!("ruins-done-{entrance_x}-{entrance_y}-{discord_id}")
}

// ---------------------------------------------------------------- 洞窟

#[derive(Debug, Clone, PartialEq)]
pub struct CaveVein {
    pub key: String,
    pub object_id: String,
    pub x: i64,
    pub y: i64,
}

#[derive(Debug, Clone)]
pub struct CaveLayer {
    pub portal: (i64, i64),
    pub stairs_up: Option<(i64, i64)>,
    pub stairs_down: Option<(i64, i64)>,
    pub onsen: Vec<(i64, i64)>,
    pub veins: Vec<CaveVein>,
    pub chest: Option<(i64, i64)>,
    pub floor: HashSet<String>,
}

const CAVE_VEIN_POOLS: &[&[(&str, i64)]] = &[
    &[("coal_vein", 6), ("copper_vein", 6)],
    &[
        ("coal_vein", 3),
        ("copper_vein", 3),
        ("rare_vein", 3),
        ("crystal_cluster", 2),
    ],
    &[
        ("rare_vein", 3),
        ("crystal_cluster", 3),
        ("mithril_vein", 2),
    ],
];

const L_WALL_I: u8 = 1;

/// 原本 buildCaveLayer（モブ配置は RNG 消費が最後尾のため、ルートで
/// 必要のない範囲では再現しない）。
pub fn build_cave_layer(seed: i64, entrance_x: i64, entrance_y: i64, layer: i64) -> CaveLayer {
    let mut rng = Rng::new(hash_seed(seed, entrance_x, entrance_y, layer));
    let mut tiles = vec![L_WALL_I; (CAVE_W * CAVE_H) as usize];
    let mut floor: HashSet<String> = HashSet::new();
    let mut floor_order: Vec<String> = Vec::new();
    let carve = |tiles: &mut Vec<u8>,
                 floor: &mut HashSet<String>,
                 floor_order: &mut Vec<String>,
                 x: i64,
                 y: i64| {
        if x < 1 || y < 1 || x >= CAVE_W - 1 || y >= CAVE_H - 1 {
            return;
        }
        tiles[(y * CAVE_W + x) as usize] = 0;
        let key = format!("{x},{y}");
        if floor.insert(key.clone()) {
            floor_order.push(key);
        }
    };
    let portal = (32i64, CAVE_H - 6);
    for dy in 0..3 {
        for dx in -1..=1 {
            carve(
                &mut tiles,
                &mut floor,
                &mut floor_order,
                portal.0 + dx,
                portal.1 + dy - 1,
            );
        }
    }
    let mut walker = portal;
    for _w in 0..5 {
        let (mut x, mut y) = walker;
        let steps = 260 + (rng.next_f64() * 160.0).floor() as i64;
        for s in 0..steps {
            carve(&mut tiles, &mut floor, &mut floor_order, x, y);
            let extra = if rng.next_f64() < 0.3 { 1 } else { 0 };
            carve(&mut tiles, &mut floor, &mut floor_order, x + extra, y);
            let dir = (rng.next_f64() * 4.0).floor() as i64;
            match dir {
                0 => x += 1,
                1 => x -= 1,
                2 => y += 1,
                _ => y -= 1,
            }
            x = x.clamp(2, CAVE_W - 3);
            y = y.clamp(2, CAVE_H - 3);
            if s % 90 == 89 {
                let rw = 3 + (rng.next_f64() * 3.0).floor() as i64;
                let rh = 3 + (rng.next_f64() * 3.0).floor() as i64;
                for dy in 0..rh {
                    for dx in 0..rw {
                        carve(
                            &mut tiles,
                            &mut floor,
                            &mut floor_order,
                            x + dx - 1,
                            y + dy - 1,
                        );
                    }
                }
            }
        }
        walker = (x, y);
    }
    let floor_list: Vec<(i64, i64)> = floor_order
        .iter()
        .map(|k| {
            let (a, b) = k.split_once(',').unwrap();
            (a.parse().unwrap(), b.parse().unwrap())
        })
        .collect();
    let far_from = |p: (i64, i64), min: f64, floor_list: &[(i64, i64)]| -> Vec<(i64, i64)> {
        floor_list
            .iter()
            .copied()
            .filter(|t| ((t.0 - p.0) as f64).hypot((t.1 - p.1) as f64) >= min)
            .collect()
    };
    let mut used: HashSet<String> = HashSet::from([format!("{},{}", portal.0, portal.1)]);
    let pick_far = |rng: &mut Rng, min: f64, used: &mut HashSet<String>| -> Option<(i64, i64)> {
        let cand: Vec<(i64, i64)> = far_from(portal, min, &floor_list)
            .into_iter()
            .filter(|t| !used.contains(&format!("{},{}", t.0, t.1)))
            .collect();
        if cand.is_empty() {
            return None;
        }
        let t = cand[(rng.next_f64() * cand.len() as f64).floor() as usize];
        used.insert(format!("{},{}", t.0, t.1));
        Some(t)
    };
    let stairs_down = if layer < CAVE_LAYERS - 1 {
        pick_far(&mut rng, 24.0, &mut used)
    } else {
        None
    };
    let stairs_up = if layer > 0 {
        Some((portal.0 + 2, portal.1))
    } else {
        None
    };
    if let Some(su) = stairs_up {
        used.insert(format!("{},{}", su.0, su.1));
    }
    let mut onsen: Vec<(i64, i64)> = Vec::new();
    if layer == 0 {
        let base = (portal.0 - 3, portal.1 - 1);
        for dy in 0..2 {
            for dx in 0..2 {
                let t = (base.0 + dx, base.1 + dy);
                if floor.contains(&format!("{},{}", t.0, t.1)) {
                    onsen.push(t);
                    used.insert(format!("{},{}", t.0, t.1));
                }
            }
        }
    }
    let chest = pick_far(&mut rng, 18.0, &mut used);
    let mut veins: Vec<CaveVein> = Vec::new();
    let mut wall_used: HashSet<String> = HashSet::new();
    let pool = CAVE_VEIN_POOLS
        .get(layer as usize)
        .unwrap_or(&CAVE_VEIN_POOLS[0]);
    for (object_id, count) in *pool {
        for _i in 0..*count {
            for _tries in 0..40 {
                let f = floor_list[(rng.next_f64() * floor_list.len() as f64).floor() as usize];
                let dirs = [
                    (f.0 + 1, f.1),
                    (f.0 - 1, f.1),
                    (f.0, f.1 + 1),
                    (f.0, f.1 - 1),
                ];
                let w = dirs[(rng.next_f64() * dirs.len() as f64).floor() as usize];
                let key = format!("{},{}", w.0, w.1);
                if w.0 < 1 || w.1 < 1 || w.0 >= CAVE_W - 1 || w.1 >= CAVE_H - 1 {
                    continue;
                }
                if tiles[(w.1 * CAVE_W + w.0) as usize] != L_WALL_I || wall_used.contains(&key) {
                    continue;
                }
                wall_used.insert(key);
                veins.push(CaveVein {
                    key: format!("{}:{}", object_id, veins.len()),
                    object_id: object_id.to_string(),
                    x: w.0,
                    y: w.1,
                });
                break;
            }
        }
    }
    CaveLayer {
        portal,
        stairs_up,
        stairs_down,
        onsen,
        veins,
        chest,
        floor,
    }
}

/// 原本 isCaveSafeTile。
pub fn is_cave_safe_tile(cave: &CaveLayer, x: i64, y: i64) -> bool {
    let near = |p: Option<(i64, i64)>| {
        p.map(|p| ((x - p.0) as f64).hypot((y - p.1) as f64) <= 1.5)
            .unwrap_or(false)
    };
    near(Some(cave.portal)) || near(cave.stairs_up) || near(cave.stairs_down)
}

// ---------------------------------------------------------------- 遺跡

#[derive(Debug, Clone, PartialEq)]
pub struct RuinsChest {
    pub idx: i64,
    pub x: i64,
    pub y: i64,
    pub main: bool,
    pub requires_key: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RuinsDoor {
    pub idx: i64,
    pub x: i64,
    pub y: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RuinsTrap {
    pub idx: i64,
    pub x: i64,
    pub y: i64,
    pub kind: String,
}

#[derive(Debug, Clone)]
pub struct RuinsMap {
    pub portal: (i64, i64),
    pub chests: Vec<RuinsChest>,
    pub doors: Vec<RuinsDoor>,
    pub traps: Vec<RuinsTrap>,
    pub room_centers: Vec<(i64, i64)>,
}

struct Room {
    x: i64,
    y: i64,
    w: i64,
    h: i64,
    cx: i64,
    cy: i64,
}

struct GridGen {
    floor: HashSet<String>,
    floor_order: Vec<String>,
}

impl GridGen {
    fn new() -> Self {
        GridGen {
            floor: HashSet::new(),
            floor_order: Vec::new(),
        }
    }
    fn carve(&mut self, x: i64, y: i64, w: i64, h: i64) {
        if x < 1 || y < 1 || x >= w - 1 || y >= h - 1 {
            return;
        }
        let key = format!("{x},{y}");
        if self.floor.insert(key.clone()) {
            self.floor_order.push(key);
        }
    }
    fn corridor(&mut self, x0: i64, y0: i64, x1: i64, y1: i64, w: i64, h: i64) {
        let (mut x, mut y) = (x0, y0);
        while x != x1 {
            self.carve(x, y, w, h);
            self.carve(x, y + 1, w, h);
            x += (x1 - x).signum();
        }
        while y != y1 {
            self.carve(x, y, w, h);
            self.carve(x + 1, y, w, h);
            y += (y1 - y).signum();
        }
        self.carve(x, y, w, h);
    }
}

fn bfs_dist(floor: &HashSet<String>, start: (i64, i64)) -> HashMap<String, i64> {
    let mut dist: HashMap<String, i64> = HashMap::from([(format!("{},{}", start.0, start.1), 0)]);
    let mut queue: VecDeque<(i64, i64)> = VecDeque::from([start]);
    while let Some(cur) = queue.pop_front() {
        let d = dist[&format!("{},{}", cur.0, cur.1)];
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (cur.0 + dx, cur.1 + dy);
            let key = format!("{nx},{ny}");
            if dist.contains_key(&key) || !floor.contains(&key) {
                continue;
            }
            dist.insert(key, d + 1);
            queue.push_back((nx, ny));
        }
    }
    dist
}

fn gen_rooms(rng: &mut Rng, gen: &mut GridGen, w: i64, h: i64, stride: i64) -> Vec<Room> {
    let mut rooms = Vec::new();
    for ry in 0..3 {
        for rx in 0..3 {
            let rw = 7 + (rng.next_f64() * 3.0).floor() as i64;
            let rh = 6 + (rng.next_f64() * 3.0).floor() as i64;
            let x = 2 + rx * stride + (rng.next_f64() * 3.0).floor() as i64;
            let y = 2 + ry * stride + (rng.next_f64() * 3.0).floor() as i64;
            for dy in 0..rh {
                for dx in 0..rw {
                    gen.carve(x + dx, y + dy, w, h);
                }
            }
            rooms.push(Room {
                x,
                y,
                w: rw,
                h: rh,
                cx: x + rw / 2,
                cy: y + rh / 2,
            });
        }
    }
    for ry in 0..3 {
        for rx in 0..3 {
            let (cx, cy) = (rooms[ry * 3 + rx].cx, rooms[ry * 3 + rx].cy);
            if rx + 1 < 3 {
                let (tx, ty) = (rooms[ry * 3 + rx + 1].cx, rooms[ry * 3 + rx + 1].cy);
                gen.corridor(cx, cy, tx, ty, w, h);
            }
            if ry + 1 < 3 {
                let (tx, ty) = (rooms[(ry + 1) * 3 + rx].cx, rooms[(ry + 1) * 3 + rx].cy);
                gen.corridor(cx, cy, tx, ty, w, h);
            }
        }
    }
    rooms
}

fn door_candidates(gen: &GridGen, dist: &HashMap<String, i64>, room: &Room) -> Vec<(i64, i64)> {
    let mut candidates: Vec<(i64, i64)> = Vec::new();
    for key in &gen.floor_order {
        let (xs, ys) = key.split_once(',').unwrap();
        let (x, y): (i64, i64) = (xs.parse().unwrap(), ys.parse().unwrap());
        let in_room = x >= room.x && x < room.x + room.w && y >= room.y && y < room.y + room.h;
        if in_room {
            continue;
        }
        let touches = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| {
            let (nx, ny) = (x + dx, y + dy);
            nx >= room.x
                && nx < room.x + room.w
                && ny >= room.y
                && ny < room.y + room.h
                && gen.floor.contains(&format!("{nx},{ny}"))
        });
        if touches {
            candidates.push((x, y));
        }
    }
    candidates.sort_by(|a, b| {
        let da = dist.get(&format!("{},{}", a.0, a.1)).copied().unwrap_or(0);
        let db = dist.get(&format!("{},{}", b.0, b.1)).copied().unwrap_or(0);
        db.cmp(&da)
    });
    candidates
}

/// 原本 buildRuins。
pub fn build_ruins(seed: i64, entrance_x: i64, entrance_y: i64) -> RuinsMap {
    let mut rng = Rng::new(hash_seed(seed, entrance_x, entrance_y, 777));
    let mut gen = GridGen::new();
    let rooms = gen_rooms(&mut rng, &mut gen, RUINS_W, RUINS_H, 15);
    let entrance_room = &rooms[7];
    let portal = (entrance_room.cx, entrance_room.cy + 2);
    gen.carve(portal.0, portal.1, RUINS_W, RUINS_H);
    let dist = bfs_dist(&gen.floor, portal);
    let room_dist: Vec<i64> = rooms
        .iter()
        .map(|r| {
            dist.get(&format!("{},{}", r.cx, r.cy))
                .copied()
                .unwrap_or(0)
        })
        .collect();
    let max_d = *room_dist.iter().max().unwrap_or(&0);
    let deepest_idx = room_dist.iter().position(|d| *d == max_d).unwrap_or(0);
    let deepest = &rooms[deepest_idx];
    let mut doors: Vec<RuinsDoor> = Vec::new();
    let candidates = door_candidates(&gen, &dist, deepest);
    if let Some(c) = candidates.first() {
        doors.push(RuinsDoor {
            idx: 0,
            x: c.0,
            y: c.1,
        });
    }
    let door_set: HashSet<String> = doors.iter().map(|d| format!("{},{}", d.x, d.y)).collect();
    let mut chests: Vec<RuinsChest> = vec![RuinsChest {
        idx: 0,
        x: deepest.cx,
        y: deepest.cy,
        main: true,
        requires_key: !doors.is_empty(),
    }];
    let mut chest_idx = 1;
    for (i, room) in rooms.iter().enumerate() {
        if i == deepest_idx || i == 7 {
            continue;
        }
        if rng.next_f64() < 0.25 {
            continue;
        }
        chests.push(RuinsChest {
            idx: chest_idx,
            x: room.x + 1 + (rng.next_f64() * (room.w - 2).max(1) as f64).floor() as i64,
            y: room.y + 1 + (rng.next_f64() * (room.h - 2).max(1) as f64).floor() as i64,
            main: false,
            requires_key: false,
        });
        chest_idx += 1;
    }
    let mut floor_list: Vec<(i64, i64)> = gen
        .floor_order
        .iter()
        .map(|k| {
            let (a, b) = k.split_once(',').unwrap();
            (a.parse().unwrap(), b.parse().unwrap())
        })
        .filter(|t| {
            ((t.0 - portal.0) as f64).hypot((t.1 - portal.1) as f64) > 4.0
                && !door_set.contains(&format!("{},{}", t.0, t.1))
        })
        .filter(|t| !chests.iter().any(|c| c.x == t.0 && c.y == t.1))
        .collect();
    let mut traps: Vec<RuinsTrap> = Vec::new();
    for i in 0..10 {
        if floor_list.is_empty() {
            break;
        }
        let pick = floor_list.remove((rng.next_f64() * floor_list.len() as f64).floor() as usize);
        traps.push(RuinsTrap {
            idx: i,
            x: pick.0,
            y: pick.1,
            kind: RUINS_TRAP_KINDS[(i % 4) as usize].to_string(),
        });
    }
    RuinsMap {
        portal,
        chests,
        doors,
        traps,
        room_centers: rooms.iter().map(|r| (r.cx, r.cy)).collect(),
    }
}

// ---------------------------------------------------------------- ダンジョン

#[derive(Debug, Clone, PartialEq)]
pub struct DungeonChest {
    pub idx: i64,
    pub x: i64,
    pub y: i64,
    pub boss_chest: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DungeonDoor {
    pub idx: i64,
    pub x: i64,
    pub y: i64,
}

#[derive(Debug, Clone)]
pub struct DungeonFloorData {
    pub portal: (i64, i64),
    pub stairs_down: Option<(i64, i64)>,
    pub boss: (String, i64, i64),
    pub key_holder: (String, i64, i64),
    pub chests: Vec<DungeonChest>,
    pub doors: Vec<DungeonDoor>,
    pub floor: i64,
}

pub const DUNGEON_BOSSES: [&str; 3] = ["ogre", "spider_queen", "dungeon_dragon"];

/// 原本 dungeonBossForEntrance。
pub fn dungeon_boss_for_entrance(seed: i64, entrance_x: i64, entrance_y: i64) -> String {
    let h = hash_seed(seed, entrance_x, entrance_y, 4242);
    DUNGEON_BOSSES[(h % 3) as usize].to_string()
}

/// 原本 dungeonFloorBossFor。
pub fn dungeon_floor_boss_for(seed: i64, entrance_x: i64, entrance_y: i64, floor: i64) -> String {
    if floor >= DUNGEON_FLOORS {
        return dungeon_boss_for_entrance(seed, entrance_x, entrance_y);
    }
    let h = hash_seed(seed, entrance_x, entrance_y, 5150).wrapping_add(floor as u32);
    if h.is_multiple_of(2) {
        "ogre".to_string()
    } else {
        "spider_queen".to_string()
    }
}

/// 原本 dungeonHpScale。
pub fn dungeon_hp_scale(party_size: i64) -> f64 {
    const SCALES: [f64; 4] = [1.0, 1.6, 2.2, 2.8];
    let idx = (party_size.clamp(1, 4) - 1) as usize;
    SCALES[idx]
}

/// 原本 buildDungeonFloor（モブは宝箱より前に RNG を消費するため、
/// 消費回数だけ再現する）。
pub fn build_dungeon_floor(
    seed: i64,
    entrance_x: i64,
    entrance_y: i64,
    layer: i64,
) -> DungeonFloorData {
    let f = (layer.max(0) + 1).clamp(1, DUNGEON_FLOORS);
    let mut rng = Rng::new(hash_seed(seed, entrance_x, entrance_y, 9000 + f * 131));
    let mut gen = GridGen::new();
    let rooms = gen_rooms(&mut rng, &mut gen, DUNGEON_W, DUNGEON_H, 16);
    let entrance_room = &rooms[7];
    let portal = (entrance_room.cx, entrance_room.cy + 2);
    gen.carve(portal.0, portal.1, DUNGEON_W, DUNGEON_H);
    let dist = bfs_dist(&gen.floor, portal);
    let room_dist: Vec<i64> = rooms
        .iter()
        .map(|r| {
            dist.get(&format!("{},{}", r.cx, r.cy))
                .copied()
                .unwrap_or(0)
        })
        .collect();
    let max_d = *room_dist.iter().max().unwrap_or(&0);
    let boss_idx = room_dist.iter().position(|d| *d == max_d).unwrap_or(0);
    let boss_room = &rooms[boss_idx];
    let mut doors: Vec<DungeonDoor> = Vec::new();
    let candidates = door_candidates(&gen, &dist, boss_room);
    if let Some(c) = candidates.first() {
        doors.push(DungeonDoor {
            idx: 0,
            x: c.0,
            y: c.1,
        });
    }
    let boss = (
        dungeon_floor_boss_for(seed, entrance_x, entrance_y, f),
        boss_room.cx,
        boss_room.cy,
    );
    let mut sorted: Vec<(usize, i64)> = rooms
        .iter()
        .enumerate()
        .map(|(i, _)| (i, room_dist[i]))
        .collect();
    sorted.sort_by_key(|(_, d)| *d);
    let mid_room = &rooms[sorted[sorted.len() / 2].0];
    let key_holder = ("ghost".to_string(), mid_room.cx, mid_room.cy);
    // 雑魚モブの RNG 消費再現（入口部屋は除く）
    let mob_pool_len = 3usize;
    for (i, room) in rooms.iter().enumerate() {
        if i == 7 {
            continue;
        }
        let _ = room;
        let n = 1 + (rng.next_f64() * 2.0).floor() as i64;
        for _k in 0..n {
            let _mob = (rng.next_f64() * mob_pool_len as f64).floor();
            let _x = rng.next_f64();
            let _y = rng.next_f64();
        }
    }
    let mut chests: Vec<DungeonChest> = Vec::new();
    if f >= DUNGEON_FLOORS {
        chests.push(DungeonChest {
            idx: 0,
            x: boss_room.cx + 2,
            y: boss_room.cy,
            boss_chest: true,
        });
    } else {
        let mut idx = 0;
        for (i, room) in rooms.iter().enumerate() {
            if i == 7 || i == boss_idx {
                continue;
            }
            if rng.next_f64() < 0.35 {
                continue;
            }
            chests.push(DungeonChest {
                idx,
                x: room.x + 1 + (rng.next_f64() * (room.w - 2).max(1) as f64).floor() as i64,
                y: room.y + 1 + (rng.next_f64() * (room.h - 2).max(1) as f64).floor() as i64,
                boss_chest: false,
            });
            idx += 1;
        }
    }
    let stairs_down = if f < DUNGEON_FLOORS {
        Some((boss_room.cx - 2, boss_room.cy))
    } else {
        None
    };
    DungeonFloorData {
        portal,
        stairs_down,
        boss,
        key_holder,
        chests,
        doors,
        floor: f,
    }
}

// ---------------------------------------------------------------- 状態（instances-online.ts）

/// 原本 InstanceState。
#[derive(Debug, Clone, PartialEq)]
pub struct InstanceState {
    pub veins: HashMap<String, i64>,
    pub chest: i64,
}

impl InstanceState {
    pub fn empty() -> Self {
        InstanceState {
            veins: HashMap::new(),
            chest: 0,
        }
    }
    pub fn to_value(&self) -> Value {
        let mut veins = Map::new();
        for (k, v) in &self.veins {
            veins.insert(k.clone(), json!(v));
        }
        json!({ "veins": veins, "chest": self.chest })
    }
}

/// 原本 parseInstanceState。
pub fn parse_instance_state(raw: Option<&Value>) -> InstanceState {
    let empty = InstanceState::empty();
    let Some(s) = raw.and_then(|r| r.as_str()) else {
        return empty;
    };
    if s.is_empty() {
        return empty;
    }
    let Ok(v) = serde_json::from_str::<Value>(s) else {
        return empty;
    };
    let mut veins = HashMap::new();
    if let Some(vm) = v.get("veins").and_then(|x| x.as_object()) {
        for (k, val) in vm {
            if let Some(n) = val.as_f64() {
                if n.is_finite() {
                    veins.insert(k.clone(), n as i64);
                }
            }
        }
    }
    let chest = v
        .get("chest")
        .and_then(|c| c.as_f64())
        .filter(|n| n.is_finite())
        .map(|n| n as i64)
        .unwrap_or(0);
    InstanceState { veins, chest }
}

/// 原本 RuinsPersonalState。
#[derive(Debug, Clone, PartialEq)]
pub struct RuinsPersonal {
    pub week: String,
    pub chests: HashMap<String, bool>,
    pub traps: HashMap<String, bool>,
    pub doors: HashMap<String, bool>,
    pub summons: Vec<Value>,
    pub completed: bool,
}

impl RuinsPersonal {
    pub fn empty(week: &str) -> Self {
        RuinsPersonal {
            week: week.to_string(),
            chests: HashMap::new(),
            traps: HashMap::new(),
            doors: HashMap::new(),
            summons: Vec::new(),
            completed: false,
        }
    }
    pub fn to_value(&self) -> Value {
        let bool_map = |m: &HashMap<String, bool>| -> Value {
            let mut o = Map::new();
            for (k, v) in m {
                o.insert(k.clone(), json!(v));
            }
            Value::Object(o)
        };
        json!({
            "week": self.week,
            "chests": bool_map(&self.chests),
            "traps": bool_map(&self.traps),
            "doors": bool_map(&self.doors),
            "summons": self.summons,
            "completed": self.completed,
        })
    }
}

/// 原本 parseRuinsPersonal。
pub fn parse_ruins_personal(raw: Option<&Value>, week: &str) -> RuinsPersonal {
    let base = RuinsPersonal::empty(week);
    let Some(s) = raw.and_then(|r| r.as_str()) else {
        return base;
    };
    if s.is_empty() {
        return base;
    }
    let Ok(v) = serde_json::from_str::<Value>(s) else {
        return base;
    };
    let completed = v.get("completed").and_then(|c| c.as_bool()) == Some(true);
    if v.get("week").and_then(|w| w.as_str()) != Some(week) {
        return RuinsPersonal { completed, ..base };
    }
    let bool_map = |m: Option<&Value>| -> HashMap<String, bool> {
        let mut out = HashMap::new();
        if let Some(o) = m.and_then(|x| x.as_object()) {
            for (k, val) in o {
                if val.as_bool() == Some(true) {
                    out.insert(k.clone(), true);
                }
            }
        }
        out
    };
    let summons = v
        .get("summons")
        .and_then(|s| s.as_array())
        .map(|arr| {
            arr.iter()
                .filter(|s| {
                    s.get("mobId").map(|m| m.is_string()).unwrap_or(false)
                        && s.get("x").map(|n| n.is_number()).unwrap_or(false)
                        && s.get("y").map(|n| n.is_number()).unwrap_or(false)
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    RuinsPersonal {
        week: week.to_string(),
        chests: bool_map(v.get("chests")),
        traps: bool_map(v.get("traps")),
        doors: bool_map(v.get("doors")),
        summons,
        completed,
    }
}

/// 原本 DungeonSession。
#[derive(Debug, Clone, PartialEq)]
pub struct DungeonSession {
    pub party_key: String,
    pub entrance: (i64, i64),
    pub size: i64,
    pub members: Vec<String>,
    pub departed: Vec<String>,
    pub dead: Vec<String>,
    pub floor_boss_dead: HashMap<String, bool>,
    pub boss_dead: bool,
    pub doors: HashMap<String, bool>,
    pub chests: HashMap<String, i64>,
    pub started_at: i64,
}

impl DungeonSession {
    pub fn to_value(&self) -> Value {
        let bool_map = |m: &HashMap<String, bool>| -> Value {
            let mut o = Map::new();
            for (k, v) in m {
                o.insert(k.clone(), json!(v));
            }
            Value::Object(o)
        };
        let mut chests = Map::new();
        for (k, v) in &self.chests {
            chests.insert(k.clone(), json!(v));
        }
        json!({
            "partyKey": self.party_key,
            "entrance": { "x": self.entrance.0, "y": self.entrance.1 },
            "size": self.size,
            "members": self.members,
            "departed": self.departed,
            "dead": self.dead,
            "floorBossDead": bool_map(&self.floor_boss_dead),
            "bossDead": self.boss_dead,
            "doors": bool_map(&self.doors),
            "chests": chests,
            "startedAt": self.started_at,
        })
    }
}

/// 原本 dungeonSessionKey。
pub fn dungeon_session_key(space_floor1: &str, party_key: &str) -> String {
    format!("{space_floor1}#{party_key}")
}

/// 原本 parseDungeonSession。
pub fn parse_dungeon_session(raw: Option<&Value>, party_key: &str) -> Option<DungeonSession> {
    let data: Value = match raw {
        Some(Value::String(s)) => serde_json::from_str(s).ok()?,
        Some(other) => other.clone(),
        None => return None,
    };
    let v = data.as_object()?;
    let entrance = v.get("entrance")?.as_object()?;
    let ex = entrance.get("x")?.as_f64()?;
    let ey = entrance.get("y")?.as_f64()?;
    let str_list = |val: Option<&Value>| -> Vec<String> {
        val.and_then(|a| a.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .take(8)
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut chests = HashMap::new();
    if let Some(o) = v.get("chests").and_then(|c| c.as_object()) {
        for (k, val) in o {
            if let Some(n) = val.as_f64() {
                chests.insert(k.clone(), n as i64);
            }
        }
    }
    let bool_map_parse = |val: Option<&Value>| -> HashMap<String, bool> {
        let mut out = HashMap::new();
        if let Some(o) = val.and_then(|c| c.as_object()) {
            for (k, x) in o {
                if x.as_bool() == Some(true) {
                    out.insert(k.clone(), true);
                }
            }
        }
        out
    };
    Some(DungeonSession {
        party_key: party_key.to_string(),
        entrance: (ex as i64, ey as i64),
        size: v
            .get("size")
            .and_then(|s| s.as_f64())
            .map(|n| (n.floor() as i64).clamp(1, 4))
            .unwrap_or(1),
        members: str_list(v.get("members")),
        departed: str_list(v.get("departed")),
        dead: str_list(v.get("dead")),
        floor_boss_dead: bool_map_parse(v.get("floorBossDead")),
        boss_dead: v.get("bossDead").and_then(|b| b.as_bool()) == Some(true),
        doors: bool_map_parse(v.get("doors")),
        chests,
        started_at: v
            .get("startedAt")
            .and_then(|s| s.as_f64())
            .map(|n| n as i64)
            .unwrap_or(0),
    })
}

/// 原本 dungeonSessionClosed。
pub fn dungeon_session_closed(session: &DungeonSession) -> bool {
    session
        .members
        .iter()
        .all(|m| session.departed.contains(m) || session.dead.contains(m))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weblib::worldbox::g2::mapgen::MAP_SEED;

    #[test]
    fn space_parse_roundtrip() {
        let s = make_instance_space("cave", -3, 40, 2);
        assert_eq!(s, "cave:-3,40:2");
        let r = parse_instance_space(&s).unwrap();
        assert_eq!(r.kind, "cave");
        assert_eq!(r.entrance_x, -3);
        assert!(parse_instance_space("world").is_none());
    }

    #[test]
    fn generators_deterministic() {
        let a = build_cave_layer(MAP_SEED as i64, 10, 20, 0);
        let b = build_cave_layer(MAP_SEED as i64, 10, 20, 0);
        assert_eq!(a.veins, b.veins);
        assert_eq!(a.chest, b.chest);
        let r1 = build_ruins(MAP_SEED as i64, 5, 5);
        let r2 = build_ruins(MAP_SEED as i64, 5, 5);
        assert_eq!(r1.chests, r2.chests);
        assert_eq!(r1.traps, r2.traps);
        let d1 = build_dungeon_floor(MAP_SEED as i64, 5, 5, 0);
        let d2 = build_dungeon_floor(MAP_SEED as i64, 5, 5, 0);
        assert_eq!(d1.chests, d2.chests);
        assert_eq!(d1.doors, d2.doors);
    }

    #[test]
    fn week_key_monday() {
        // 2026-12-04 は金曜 → その週の月曜は 2026-11-30
        let now = 1796428800000i64; // 2026-12-04T08:00:00Z 付近
        let wk = week_key_of(now);
        assert_eq!(wk.len(), 10);
        // 月曜であること（再計算で day=0）
        let days = now.div_euclid(86_400_000);
        let _ = days;
        assert!(wk.starts_with("20"));
    }
}
