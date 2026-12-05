//! インスタンス空間（洞窟・遺跡・ダンジョン）の決定的生成（純粋ロジック）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/instances.ts + rng.ts。
//! JS の imul / >>>0 / mulberry32 を u32 演算で厳密に再現し、床タイルの
//! 集合は挿入順（JS の Set の反復順）を保持する。検証は原本 TS を Node で
//! 実行したタイルチェックサム・配置との照合テストで行う。
//! モブ配置は次バッチ（戦闘）の担当だが、ダンジョンでは宝箱の抽選が
//! モブ抽選の後にあるため、乱数消費だけは原本どおりに進める。

use std::collections::HashSet;

use crate::wb_lobby::{InteriorData, LobbyObj, L_DARK, L_MARBLE, L_SAND, L_WALL};

/// JS の `(v * 2654435761) >>> 0`（f64 乗算 → ToUint32）。
fn js_mul_u32(v: i64) -> u32 {
    let p = v as f64 * 2654435761.0;
    p.trunc().rem_euclid(4294967296.0) as u32
}

/// instances.ts の hashSeed。
pub fn hash_seed(seed: i64, ex: i64, ey: i64, layer: i64) -> u32 {
    let mut h: u32 = ((seed as i32) ^ (0x9e3779b9u32 as i32)) as u32;
    for v in [ex, ey, layer] {
        h ^= js_mul_u32(v);
        h = (h ^ (h >> 13)).wrapping_mul(16777619);
    }
    h
}

/// mulberry32（rng.ts の makeRng）。
pub struct Mulberry32 {
    s: u32,
}

impl Mulberry32 {
    pub fn new(seed: u32) -> Mulberry32 {
        Mulberry32 { s: seed }
    }

    pub fn next(&mut self) -> f64 {
        self.s = self.s.wrapping_add(0x6d2b79f5);
        let s = self.s;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        ((t ^ (t >> 14)) as f64) / 4294967296.0
    }

    /// Math.floor(rng() * n)。
    fn below(&mut self, n: i32) -> i32 {
        (self.next() * n as f64).floor() as i32
    }
}

/// インスタンス空間 ID の分解。
#[derive(Debug, Clone, PartialEq)]
pub struct InstanceRef {
    /// "cave" | "ruins" | "dungeon"
    pub kind: &'static str,
    pub entrance_x: i64,
    pub entrance_y: i64,
    pub layer: i64,
}

/// 空間 ID を作る（makeInstanceSpace）。
pub fn make_instance_space(kind: &str, entrance_x: i64, entrance_y: i64, layer: i64) -> String {
    format!("{}:{},{}:{}", kind, entrance_x, entrance_y, layer.max(0))
}

/// BFS 距離が最大の部屋のインデックス（JS の indexOf(Math.max) = 最初の最大）。
fn first_max_idx(values: &[i32]) -> usize {
    let mut best = 0usize;
    for (i, v) in values.iter().enumerate() {
        if *v > values[best] {
            best = i;
        }
    }
    best
}

/// 空間 ID を分解する（parseInstanceSpace、正規表現と等価）。
pub fn parse_instance_space(space: &str) -> Option<InstanceRef> {
    let mut found = None;
    for (kind, prefix) in [
        ("cave", "cave:"),
        ("ruins", "ruins:"),
        ("dungeon", "dungeon:"),
    ] {
        if let Some(r) = space.strip_prefix(prefix) {
            found = Some((kind, r));
            break;
        }
    }
    let (kind, rest) = found?;
    fn take_int(s: &str, signed: bool) -> Option<(i64, &str)> {
        let (neg, digits_str) = if signed && s.starts_with('-') {
            (true, &s[1..])
        } else {
            (false, s)
        };
        let digits: usize = digits_str
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .count();
        if digits == 0 {
            return None;
        }
        let v: i64 = digits_str[..digits].parse().ok()?;
        Some((if neg { -v } else { v }, &digits_str[digits..]))
    }
    let (ex, rest) = take_int(rest, true)?;
    let rest = rest.strip_prefix(',')?;
    let (ey, rest) = take_int(rest, true)?;
    let rest = rest.strip_prefix(':')?;
    let (layer, rest) = take_int(rest, false)?;
    if !rest.is_empty() {
        return None;
    }
    Some(InstanceRef {
        kind,
        entrance_x: ex,
        entrance_y: ey,
        layer,
    })
}

/// 期間ダンジョンの入口（events.ts の EVENT_DUNGEON_ENTRANCE）。
pub const EVENT_DUNGEON_ENTRANCE: (i64, i64) = (-9999, -9999);

// ---------------------------------------------------------------- 明かり

/// 明かりの半径（タイル）。松明 6 / ランプ 9 が基準、無しは足元のみ。
pub fn light_radius_tiles(has_lamp: bool, has_torch: bool) -> f64 {
    if has_lamp {
        9.0
    } else if has_torch {
        6.0
    } else {
        2.5
    }
}

/// 設置物が周りを照らす半径（タイル）。0 は光らない。
pub fn placed_light_radius_tiles(item_id: &str) -> f64 {
    match item_id {
        "lamp" => 9.0,
        "glowstone_block" => 7.0,
        "torch" => 6.0,
        "lava_block" => 6.0,
        "campfire" => 5.0,
        "magma_block" => 5.0,
        _ => 0.0,
    }
}

// ---------------------------------------------------------------- 生成の土台

/// 床タイル集合（JS の Set と同じ挿入順を保持する）。
struct FloorSet {
    order: Vec<(i32, i32)>,
    set: HashSet<(i32, i32)>,
}

impl FloorSet {
    fn new() -> FloorSet {
        FloorSet {
            order: Vec::new(),
            set: HashSet::new(),
        }
    }

    fn add(&mut self, x: i32, y: i32) {
        if self.set.insert((x, y)) {
            self.order.push((x, y));
        }
    }

    fn contains(&self, x: i32, y: i32) -> bool {
        self.set.contains(&(x, y))
    }
}

struct Gen {
    w: i32,
    h: i32,
    tiles: Vec<u8>,
    floor: FloorSet,
}

impl Gen {
    fn new(w: i32, h: i32, fill: u8) -> Gen {
        Gen {
            w,
            h,
            tiles: vec![fill; (w * h) as usize],
            floor: FloorSet::new(),
        }
    }

    fn carve(&mut self, x: i32, y: i32, tile: u8) {
        if x < 1 || y < 1 || x >= self.w - 1 || y >= self.h - 1 {
            return;
        }
        self.tiles[(y * self.w + x) as usize] = tile;
        self.floor.add(x, y);
    }

    fn finish(self, objects: Vec<LobbyObj>) -> InteriorData {
        let mut blocked = HashSet::new();
        for o in &objects {
            if o.solid {
                blocked.insert((o.x, o.y));
            }
        }
        InteriorData {
            width: self.w,
            height: self.h,
            tiles: self.tiles,
            objects,
            npcs: Vec::new(),
            blocked,
        }
    }
}

/// 入口から min 以上離れた床から決定的に1つ選ぶ（instances.ts の pickFar）。
fn pick_far(
    rng: &mut Mulberry32,
    floor_list: &[(i32, i32)],
    from: (i32, i32),
    min: f64,
    used: &mut HashSet<(i32, i32)>,
) -> Option<(i32, i32)> {
    let cand: Vec<(i32, i32)> = floor_list
        .iter()
        .copied()
        .filter(|t| {
            ((t.0 - from.0) as f64).hypot((t.1 - from.1) as f64) >= min && !used.contains(t)
        })
        .collect();
    if cand.is_empty() {
        return None;
    }
    let t = cand[rng.below(cand.len() as i32) as usize];
    used.insert(t);
    Some(t)
}

fn obj(sprite: &'static str, x: i32, y: i32, solid: bool) -> LobbyObj {
    LobbyObj {
        sprite,
        x,
        y,
        w: 1,
        h: 1,
        solid,
        secret: false,
        station: None,
        genre: None,
        arcade: None,
    }
}

// ---------------------------------------------------------------- 洞窟

pub const CAVE_W: i32 = 64;
pub const CAVE_H: i32 = 64;
pub const CAVE_LAYERS: i64 = 3;
/// 宝箱の再出現（6時間）。
pub const CAVE_CHEST_RESPAWN_MS: f64 = 6.0 * 60.0 * 60.0 * 1000.0;

#[derive(Debug, Clone, PartialEq)]
pub struct CaveVein {
    /// 枯渇状態のキー（層内で一意）。
    pub key: String,
    pub object_id: &'static str,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone)]
/// 一部のフィールド（宝箱・部屋中心・フロア番号）は行為/戦闘の
/// 次バッチで使うため、ここでは保持だけする。
#[allow(dead_code)]
pub struct CaveData {
    pub data: InteriorData,
    pub portal: (i32, i32),
    pub stairs_up: Option<(i32, i32)>,
    pub stairs_down: Option<(i32, i32)>,
    pub onsen: Vec<(i32, i32)>,
    pub veins: Vec<CaveVein>,
    pub chest: Option<(i32, i32)>,
}

const CAVE_VEIN_POOLS: &[&[(&str, i32)]] = &[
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

/// 洞窟の1層を決定的に生成する。
pub fn build_cave_layer(seed: i64, entrance_x: i64, entrance_y: i64, layer: i64) -> CaveData {
    let mut rng = Mulberry32::new(hash_seed(seed, entrance_x, entrance_y, layer));
    let mut gen = Gen::new(CAVE_W, CAVE_H, L_WALL);
    let portal = (32, CAVE_H - 6);
    for dy in 0..3 {
        for dx in -1..=1 {
            gen.carve(portal.0 + dx, portal.1 + dy - 1, L_DARK);
        }
    }
    let mut start = portal;
    for _w in 0..5 {
        let (mut x, mut y) = start;
        let steps = 260 + rng.below(160);
        for s in 0..steps {
            gen.carve(x, y, L_DARK);
            let extra = if rng.next() < 0.3 { 1 } else { 0 };
            gen.carve(x + extra, y, L_DARK);
            let dir = rng.below(4);
            match dir {
                0 => x += 1,
                1 => x -= 1,
                2 => y += 1,
                _ => y -= 1,
            }
            x = x.clamp(2, CAVE_W - 3);
            y = y.clamp(2, CAVE_H - 3);
            if s % 90 == 89 {
                let rw = 3 + rng.below(3);
                let rh = 3 + rng.below(3);
                for dy in 0..rh {
                    for dx in 0..rw {
                        gen.carve(x + dx - 1, y + dy - 1, L_DARK);
                    }
                }
            }
        }
        start = (x, y);
    }
    let floor_list = gen.floor.order.clone();
    let mut used: HashSet<(i32, i32)> = HashSet::new();
    used.insert(portal);

    let stairs_down = if layer < CAVE_LAYERS - 1 {
        pick_far(&mut rng, &floor_list, portal, 24.0, &mut used)
    } else {
        None
    };
    let stairs_up = if layer > 0 {
        Some((portal.0 + 2, portal.1))
    } else {
        None
    };
    if let Some(up) = stairs_up {
        used.insert(up);
    }

    let mut onsen: Vec<(i32, i32)> = Vec::new();
    if layer == 0 {
        let base = (portal.0 - 3, portal.1 - 1);
        for dy in 0..2 {
            for dx in 0..2 {
                let t = (base.0 + dx, base.1 + dy);
                if gen.floor.contains(t.0, t.1) {
                    gen.tiles[(t.1 * CAVE_W + t.0) as usize] = L_SAND;
                    onsen.push(t);
                    used.insert(t);
                }
            }
        }
    }

    let chest = pick_far(&mut rng, &floor_list, portal, 18.0, &mut used);

    // 鉱脈: 床に隣接する壁タイルへ貼る。
    let mut veins: Vec<CaveVein> = Vec::new();
    let mut wall_used: HashSet<(i32, i32)> = HashSet::new();
    let pool: &[(&str, i32)] = if layer >= 0 && (layer as usize) < CAVE_VEIN_POOLS.len() {
        CAVE_VEIN_POOLS[layer as usize]
    } else {
        CAVE_VEIN_POOLS[0]
    };
    // objectId はプールの文字列リテラルを &'static 化する。
    let static_id = |id: &str| -> &'static str {
        match id {
            "coal_vein" => "coal_vein",
            "copper_vein" => "copper_vein",
            "rare_vein" => "rare_vein",
            "crystal_cluster" => "crystal_cluster",
            _ => "mithril_vein",
        }
    };
    for (object_id, count) in pool {
        for _i in 0..*count {
            for _tries in 0..40 {
                let f = floor_list[rng.below(floor_list.len() as i32) as usize];
                let dirs = [(1, 0), (-1, 0), (0, 1), (0, -1)];
                let w = dirs[rng.below(4) as usize];
                let wt = (f.0 + w.0, f.1 + w.1);
                if wt.0 < 1 || wt.1 < 1 || wt.0 >= CAVE_W - 1 || wt.1 >= CAVE_H - 1 {
                    continue;
                }
                if gen.tiles[(wt.1 * CAVE_W + wt.0) as usize] != L_WALL || wall_used.contains(&wt) {
                    continue;
                }
                wall_used.insert(wt);
                veins.push(CaveVein {
                    key: format!("{}:{}", object_id, veins.len()),
                    object_id: static_id(object_id),
                    x: wt.0,
                    y: wt.1,
                });
                break;
            }
        }
    }

    let mut objects = vec![obj("warp_pad", portal.0, portal.1, false)];
    if let Some(d) = stairs_down {
        objects.push(obj("stairs", d.0, d.1, false));
    }
    if let Some(u) = stairs_up {
        objects.push(obj("stairs", u.0, u.1, false));
    }
    for v in &veins {
        objects.push(obj(v.object_id, v.x, v.y, true));
    }
    if let Some(c) = chest {
        objects.push(obj("cave_chest", c.0, c.1, true));
    }
    CaveData {
        data: gen.finish(objects),
        portal,
        stairs_up,
        stairs_down,
        onsen,
        veins,
        chest,
    }
}

// ---------------------------------------------------------------- 遺跡

pub const RUINS_W: i32 = 48;
pub const RUINS_H: i32 = 48;

#[derive(Debug, Clone, PartialEq)]
pub struct RuinsChest {
    pub idx: i32,
    pub x: i32,
    pub y: i32,
    pub main: bool,
    pub requires_key: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RuinsTrap {
    pub idx: i32,
    pub x: i32,
    pub y: i32,
    /// "damage" | "poison" | "alarm" | "teleport"
    pub kind: &'static str,
}

#[derive(Debug, Clone)]
/// 一部のフィールド（宝箱・部屋中心・フロア番号）は行為/戦闘の
/// 次バッチで使うため、ここでは保持だけする。
#[allow(dead_code)]
pub struct RuinsData {
    pub data: InteriorData,
    pub portal: (i32, i32),
    pub chests: Vec<RuinsChest>,
    pub doors: Vec<(i32, i32, i32)>, // (idx, x, y)
    pub traps: Vec<RuinsTrap>,
    pub room_centers: Vec<(i32, i32)>,
}

const RUINS_TRAP_KINDS: &[&str] = &["damage", "poison", "alarm", "teleport"];

#[derive(Clone, Copy)]
struct Room {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    cx: i32,
    cy: i32,
}

fn build_rooms(rng: &mut Mulberry32, gen: &mut Gen, stride: i32, tile: u8) -> Vec<Room> {
    let mut rooms = Vec::new();
    for ry in 0..3 {
        for rx in 0..3 {
            let w = 7 + rng.below(3);
            let h = 6 + rng.below(3);
            let x = 2 + rx * stride + rng.below(3);
            let y = 2 + ry * stride + rng.below(3);
            for dy in 0..h {
                for dx in 0..w {
                    gen.carve(x + dx, y + dy, tile);
                }
            }
            rooms.push(Room {
                x,
                y,
                w,
                h,
                cx: x + w / 2,
                cy: y + h / 2,
            });
        }
    }
    rooms
}

fn carve_corridors(gen: &mut Gen, rooms: &[Room], tile: u8) {
    fn corridor(gen: &mut Gen, x0: i32, y0: i32, x1: i32, y1: i32, tile: u8) {
        let (mut x, mut y) = (x0, y0);
        while x != x1 {
            gen.carve(x, y, tile);
            gen.carve(x, y + 1, tile);
            x += (x1 - x).signum();
        }
        while y != y1 {
            gen.carve(x, y, tile);
            gen.carve(x + 1, y, tile);
            y += (y1 - y).signum();
        }
        gen.carve(x, y, tile);
    }
    for ry in 0..3usize {
        for rx in 0..3usize {
            let room = rooms[ry * 3 + rx];
            if rx + 1 < 3 {
                let next = rooms[ry * 3 + rx + 1];
                corridor(gen, room.cx, room.cy, next.cx, next.cy, tile);
            }
            if ry + 1 < 3 {
                let next = rooms[(ry + 1) * 3 + rx];
                corridor(gen, room.cx, room.cy, next.cx, next.cy, tile);
            }
        }
    }
}

/// 床の BFS 距離（portal から）。
fn bfs_dist(floor: &FloorSet, portal: (i32, i32)) -> std::collections::HashMap<(i32, i32), i32> {
    let mut dist = std::collections::HashMap::new();
    let mut queue = std::collections::VecDeque::new();
    dist.insert(portal, 0);
    queue.push_back(portal);
    while let Some(cur) = queue.pop_front() {
        let d = dist[&cur];
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let n = (cur.0 + dx, cur.1 + dy);
            if dist.contains_key(&n) || !floor.contains(n.0, n.1) {
                continue;
            }
            dist.insert(n, d + 1);
            queue.push_back(n);
        }
    }
    dist
}

/// 最奥部屋の境界に接する通路タイル（BFS 距離最大の候補）。扉の位置決め。
fn door_candidate(
    floor: &FloorSet,
    dist: &std::collections::HashMap<(i32, i32), i32>,
    room: &Room,
) -> Option<(i32, i32)> {
    let mut candidates: Vec<(i32, i32)> = Vec::new();
    for (x, y) in &floor.order {
        let in_room = *x >= room.x && *x < room.x + room.w && *y >= room.y && *y < room.y + room.h;
        if in_room {
            continue;
        }
        let touches = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| {
            let (nx, ny) = (x + dx, y + dy);
            nx >= room.x
                && nx < room.x + room.w
                && ny >= room.y
                && ny < room.y + room.h
                && floor.contains(nx, ny)
        });
        if touches {
            candidates.push((*x, *y));
        }
    }
    // JS の安定ソート（距離の降順）。同距離は床の挿入順を保つ。
    candidates.sort_by(|a, b| {
        let da = dist.get(b).copied().unwrap_or(0);
        let db = dist.get(a).copied().unwrap_or(0);
        da.cmp(&db)
    });
    candidates.into_iter().next()
}

/// 遺跡を決定的に生成する（部屋＋通路型、48×48）。
pub fn build_ruins(seed: i64, entrance_x: i64, entrance_y: i64) -> RuinsData {
    let mut rng = Mulberry32::new(hash_seed(seed, entrance_x, entrance_y, 777));
    let mut gen = Gen::new(RUINS_W, RUINS_H, L_WALL);
    let rooms = build_rooms(&mut rng, &mut gen, 15, L_MARBLE);
    carve_corridors(&mut gen, &rooms, L_MARBLE);

    let entrance_room = rooms[7];
    let portal = (entrance_room.cx, entrance_room.cy + 2);
    gen.carve(portal.0, portal.1, L_MARBLE);
    let dist = bfs_dist(&gen.floor, portal);
    let room_dist: Vec<i32> = rooms
        .iter()
        .map(|r| dist.get(&(r.cx, r.cy)).copied().unwrap_or(0))
        .collect();
    let deepest_idx = first_max_idx(&room_dist);
    let deepest = rooms[deepest_idx];

    let mut doors: Vec<(i32, i32, i32)> = Vec::new();
    if let Some(d) = door_candidate(&gen.floor, &dist, &deepest) {
        doors.push((0, d.0, d.1));
    }
    let door_set: HashSet<(i32, i32)> = doors.iter().map(|d| (d.1, d.2)).collect();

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
        if rng.next() < 0.25 {
            continue;
        }
        chests.push(RuinsChest {
            idx: chest_idx,
            x: room.x + 1 + rng.below((room.w - 2).max(1)),
            y: room.y + 1 + rng.below((room.h - 2).max(1)),
            main: false,
            requires_key: false,
        });
        chest_idx += 1;
    }

    let mut floor_list: Vec<(i32, i32)> = gen
        .floor
        .order
        .iter()
        .copied()
        .filter(|t| {
            ((t.0 - portal.0) as f64).hypot((t.1 - portal.1) as f64) > 4.0 && !door_set.contains(t)
        })
        .filter(|t| !chests.iter().any(|c| c.x == t.0 && c.y == t.1))
        .collect();
    let mut traps: Vec<RuinsTrap> = Vec::new();
    for i in 0..10 {
        if floor_list.is_empty() {
            break;
        }
        let pick = floor_list.remove(rng.below(floor_list.len() as i32) as usize);
        traps.push(RuinsTrap {
            idx: i,
            x: pick.0,
            y: pick.1,
            kind: RUINS_TRAP_KINDS[(i % 4) as usize],
        });
    }

    let mut objects = vec![obj("warp_pad", portal.0, portal.1, false)];
    for d in &doors {
        objects.push(obj("gold_door", d.1, d.2, true));
    }
    for c in &chests {
        objects.push(obj("ruins_chest", c.x, c.y, true));
    }
    RuinsData {
        data: gen.finish(objects),
        portal,
        chests,
        doors,
        traps,
        room_centers: rooms.iter().map(|r| (r.cx, r.cy)).collect(),
    }
}

// ---------------------------------------------------------------- ダンジョン

pub const DUNGEON_W: i32 = 52;
pub const DUNGEON_H: i32 = 52;
pub const DUNGEON_FLOORS: i64 = 4;

#[derive(Debug, Clone, PartialEq)]
pub struct DungeonChest {
    pub idx: i32,
    pub x: i32,
    pub y: i32,
    pub boss_chest: bool,
}

#[derive(Debug, Clone)]
/// 一部のフィールド（宝箱・部屋中心・フロア番号）は行為/戦闘の
/// 次バッチで使うため、ここでは保持だけする。
#[allow(dead_code)]
pub struct DungeonData {
    pub data: InteriorData,
    pub portal: (i32, i32),
    pub stairs_down: Option<(i32, i32)>,
    pub chests: Vec<DungeonChest>,
    pub doors: Vec<(i32, i32, i32)>, // (idx, x, y)
    pub floor: i64,
}

/// ダンジョンの1フロアを決定的に生成する。
pub fn build_dungeon_floor(seed: i64, entrance_x: i64, entrance_y: i64, layer: i64) -> DungeonData {
    let f = (layer + 1).clamp(1, DUNGEON_FLOORS);
    let mut rng = Mulberry32::new(hash_seed(seed, entrance_x, entrance_y, 9000 + f * 131));
    let mut gen = Gen::new(DUNGEON_W, DUNGEON_H, L_WALL);
    let rooms = build_rooms(&mut rng, &mut gen, 16, L_DARK);
    carve_corridors(&mut gen, &rooms, L_DARK);

    let entrance_room = rooms[7];
    let portal = (entrance_room.cx, entrance_room.cy + 2);
    gen.carve(portal.0, portal.1, L_DARK);
    let dist = bfs_dist(&gen.floor, portal);
    let room_dist: Vec<i32> = rooms
        .iter()
        .map(|r| dist.get(&(r.cx, r.cy)).copied().unwrap_or(0))
        .collect();
    let boss_idx = first_max_idx(&room_dist);
    let boss_room = rooms[boss_idx];

    let mut doors: Vec<(i32, i32, i32)> = Vec::new();
    if let Some(d) = door_candidate(&gen.floor, &dist, &boss_room) {
        doors.push((0, d.0, d.1));
    }

    // 雑魚モブの抽選（乱数消費だけを再現する。配置自体は次バッチ）。
    let mob_pool: &[&str] = if f == 1 {
        &["skeleton", "slime", "spider"]
    } else if f == 2 {
        &["skeleton", "spider", "ghost"]
    } else {
        &["ghost", "skeleton", "spider"]
    };
    for (i, room) in rooms.iter().enumerate() {
        if i == 7 {
            continue;
        }
        let n = 1 + rng.below(2);
        for _k in 0..n {
            let _mob = mob_pool[rng.below(mob_pool.len() as i32) as usize];
            let _x = room.x + 1 + rng.below((room.w - 2).max(1));
            let _y = room.y + 1 + rng.below((room.h - 2).max(1));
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
            if rng.next() < 0.35 {
                continue;
            }
            chests.push(DungeonChest {
                idx,
                x: room.x + 1 + rng.below((room.w - 2).max(1)),
                y: room.y + 1 + rng.below((room.h - 2).max(1)),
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

    let mut objects = vec![obj("warp_pad", portal.0, portal.1, false)];
    if let Some(s) = stairs_down {
        objects.push(obj("stairs", s.0, s.1, false));
    }
    for d in &doors {
        objects.push(obj("gold_door", d.1, d.2, true));
    }
    for c in &chests {
        objects.push(obj("dungeon_chest", c.x, c.y, true));
    }
    DungeonData {
        data: gen.finish(objects),
        portal,
        stairs_down,
        chests,
        doors,
        floor: f,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wb_lobby::tile_checksum;

    #[test]
    fn instance_space_roundtrip() {
        assert_eq!(make_instance_space("cave", -12, 34, 2), "cave:-12,34:2");
        let p = parse_instance_space("dungeon:100,-200:3").expect("parse");
        assert_eq!(p.kind, "dungeon");
        assert_eq!(p.entrance_x, 100);
        assert_eq!(p.entrance_y, -200);
        assert_eq!(p.layer, 3);
        assert!(parse_instance_space("world").is_none());
        assert!(parse_instance_space("cave:1,2").is_none());
        assert!(parse_instance_space("cave:1,2:3x").is_none());
    }

    #[test]
    fn cave_matches_oracle() {
        // 原本 TS（シード 20240607, 入口 -12,34）を Node で実行した値。
        let cases = [
            (0i64, 1725764157u32, 13usize),
            (1, 2430175603, 12),
            (2, 7263495, 9),
            (5, 1439357227, 13),
        ];
        for (layer, sum, blocked) in cases {
            let d = build_cave_layer(20240607, -12, 34, layer);
            assert_eq!(tile_checksum(&d.data.tiles), sum, "layer {layer}");
            assert_eq!(d.data.blocked.len(), blocked, "layer {layer}");
        }
        let d0 = build_cave_layer(20240607, -12, 34, 0);
        assert_eq!(d0.portal, (32, 58));
        assert!(d0.stairs_down.is_some());
        assert!(d0.stairs_up.is_none());
        assert!(!d0.onsen.is_empty());
        let d2 = build_cave_layer(20240607, -12, 34, 2);
        assert!(d2.stairs_down.is_none());
        assert!(d2.stairs_up.is_some());
    }

    #[test]
    fn ruins_matches_oracle() {
        let d = build_ruins(20240607, 7, -3);
        assert_eq!(tile_checksum(&d.data.tiles), 2269368178);
        assert_eq!(d.data.blocked.len(), 9);
        assert_eq!(d.traps.len(), 10);
        assert!(d.chests.iter().any(|c| c.main));
    }

    #[test]
    fn dungeon_matches_oracle() {
        let cases = [
            (0i64, 2766656418u32, 6usize),
            (1, 2640524203, 6),
            (3, 2164538730, 2),
        ];
        for (layer, sum, blocked) in cases {
            let d = build_dungeon_floor(20240607, 100, 200, layer);
            assert_eq!(tile_checksum(&d.data.tiles), sum, "layer {layer}");
            assert_eq!(d.data.blocked.len(), blocked, "layer {layer}");
            assert_eq!(d.floor, layer + 1);
        }
    }

    #[test]
    fn light_radius_rules() {
        assert_eq!(light_radius_tiles(false, false), 2.5);
        assert_eq!(light_radius_tiles(false, true), 6.0);
        assert_eq!(light_radius_tiles(true, true), 9.0);
        assert_eq!(placed_light_radius_tiles("campfire"), 5.0);
        assert_eq!(placed_light_radius_tiles("stone_block"), 0.0);
    }
}
