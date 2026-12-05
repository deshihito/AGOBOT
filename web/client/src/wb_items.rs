//! WORLD BOX のアイテム定義（純粋ロジック）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/items.ts（834 行）を完全移植。
//! カタログ（ITEMS / RECIPES / CROPS / ITEM_ICON_IDS）は原本 TS から
//! 機械抽出して生成した（手転記なし）。アイコンは原本どおり、
//! ITEM_ICON_IDS に含まれる id に `/img/worldbox/items/<id>.png` が付く。

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemCategory {
    Food,
    Material,
    Crafted,
    Special,
    Tool,
    Block,
    Seed,
    Crop,
    Furniture,
}

impl ItemCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            ItemCategory::Food => "food",
            ItemCategory::Material => "material",
            ItemCategory::Crafted => "crafted",
            ItemCategory::Special => "special",
            ItemCategory::Tool => "tool",
            ItemCategory::Block => "block",
            ItemCategory::Seed => "seed",
            ItemCategory::Crop => "crop",
            ItemCategory::Furniture => "furniture",
        }
    }
}

/// 道具の種類。ワールド上の行為（伐採・採掘・耕作・戦闘）の前提になる。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToolKind {
    Axe,
    Pickaxe,
    Sword,
    Hoe,
}

impl ToolKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            ToolKind::Axe => "axe",
            ToolKind::Pickaxe => "pickaxe",
            ToolKind::Sword => "sword",
            ToolKind::Hoe => "hoe",
        }
    }
    pub fn from_str(s: &str) -> Option<ToolKind> {
        Some(match s {
            "axe" => ToolKind::Axe,
            "pickaxe" => ToolKind::Pickaxe,
            "sword" => ToolKind::Sword,
            "hoe" => ToolKind::Hoe,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ItemDef {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub category: ItemCategory,
    /// ショップの販売価格（コイン）。売却はこの割合（SELL_RATE）。
    pub price: i64,
    /// 食べたときの空腹度回復量（food / crop のみ）。
    pub hunger: Option<i64>,
    /// 食べた・使ったときの HP 回復量（食事の一部と薬）。
    pub heal: Option<i64>,
    /// 使うと毒を治す（薬・一部の飲み物）。
    pub cure_poison: Option<bool>,
    /// 食べると付く持続効果（warm / alert と分数）。
    pub buff: Option<(&'static str, i64)>,
    /// 食べた/飲んだ後に手元へ戻る容器のアイテム ID。
    pub container_return: Option<&'static str>,
    /// 道具の種類（tool のみ）。
    pub tool: Option<ToolKind>,
    /// 道具の素材段位 1=木 2=石 3=鉄（tool のみ）。
    pub tier: Option<i64>,
    /// 耐久の目安（block=壊されにくさ、tool=使用回数）。
    pub durability: Option<i64>,
    /// 施設（作業台・家具など）: ブロック層に置くと占有するが通過できる。
    pub facility: Option<bool>,
    /// この素材はそのままこのブロックとして置ける（基本素材の直接設置）。
    pub places_block: Option<&'static str>,
    /// 硬いブロック（耐久50以上）を掘るのに要る道具（block のみ）。
    pub mine_tool: Option<ToolKind>,
}

impl ItemDef {
    /// ドット絵アイコンのパス（public 配下）。無いアイテムは文字で出す。
    pub fn icon(&self) -> Option<String> {
        if ITEM_ICON_IDS.contains(&self.id) {
            Some(format!("/img/worldbox/items/{}.png", self.id))
        } else {
            None
        }
    }
}

const fn item(
    id: &'static str,
    name: &'static str,
    desc: &'static str,
    category: ItemCategory,
    price: i64,
) -> ItemDef {
    ItemDef {
        id,
        name,
        desc,
        category,
        price,
        hunger: None,
        heal: None,
        cure_poison: None,
        buff: None,
        container_return: None,
        tool: None,
        tier: None,
        durability: None,
        facility: None,
        places_block: None,
        mine_tool: None,
    }
}

pub static ITEMS: &[ItemDef] = &[
    ItemDef {
        hunger: Some(5),
        ..item(
            "wheat",
            "小麦",
            "そのままでも少し食べられる素材",
            ItemCategory::Food,
            60,
        )
    },
    ItemDef {
        hunger: Some(20),
        ..item("bread", "パン", "軽くつまむ", ItemCategory::Food, 100)
    },
    ItemDef {
        hunger: Some(30),
        ..item(
            "onigiri",
            "おにぎり",
            "手軽な携行食",
            ItemCategory::Food,
            150,
        )
    },
    ItemDef {
        hunger: Some(15),
        ..item(
            "energy_drink",
            "エナジードリンク",
            "すばやく回復",
            ItemCategory::Food,
            250,
        )
    },
    ItemDef {
        hunger: Some(10),
        container_return: Some("bucket"),
        ..item(
            "water_bucket",
            "水入りバケツ",
            "井戸で汲んだ水。飲むとバケツに戻る",
            ItemCategory::Food,
            100,
        )
    },
    ItemDef {
        hunger: Some(55),
        heal: Some(8),
        ..item("meal", "定食", "しっかり食べる", ItemCategory::Food, 300)
    },
    ItemDef {
        hunger: Some(45),
        ..item("cake", "ケーキ", "甘いごほうび", ItemCategory::Food, 400)
    },
    ItemDef {
        hunger: Some(80),
        ..item(
            "bento",
            "幕の内弁当",
            "品数たっぷり",
            ItemCategory::Food,
            450,
        )
    },
    ItemDef {
        hunger: Some(100),
        heal: Some(20),
        ..item(
            "feast",
            "フルコース",
            "満腹まで食べる",
            ItemCategory::Food,
            500,
        )
    },
    ItemDef {
        places_block: Some("oak_log"),
        ..item("wood", "木材", "基本の素材", ItemCategory::Material, 80)
    },
    ItemDef {
        places_block: Some("stone_block"),
        ..item("stone", "石材", "基本の素材", ItemCategory::Material, 80)
    },
    item(
        "herb",
        "薬草",
        "薬の素材になる草",
        ItemCategory::Material,
        120,
    ),
    item("cloth", "布", "織物の素材", ItemCategory::Material, 160),
    item("glass", "ガラス", "透明な素材", ItemCategory::Material, 180),
    item(
        "iron_ore",
        "鉄鉱石",
        "金属の素材",
        ItemCategory::Material,
        200,
    ),
    item(
        "gold_ore",
        "金鉱石",
        "高価な金属の素材",
        ItemCategory::Material,
        600,
    ),
    item(
        "mithril",
        "ミスリル",
        "希少な魔法金属",
        ItemCategory::Material,
        1500,
    ),
    item(
        "carving",
        "木彫りの置物",
        "木材を彫った工芸品",
        ItemCategory::Crafted,
        450,
    ),
    item(
        "lantern",
        "石のランタン",
        "石とガラスの明かり",
        ItemCategory::Crafted,
        600,
    ),
    item(
        "blanket",
        "毛布",
        "布を重ねた防寒具",
        ItemCategory::Crafted,
        560,
    ),
    ItemDef {
        hunger: Some(60),
        heal: Some(35),
        cure_poison: Some(true),
        ..item(
            "potion",
            "薬草ポーション",
            "飲むと空腹度とHPが回復し、毒も治す",
            ItemCategory::Crafted,
            760,
        )
    },
    ItemDef {
        heal: Some(5),
        cure_poison: Some(true),
        ..item(
            "antidote",
            "解毒薬",
            "毒を治す薬",
            ItemCategory::Crafted,
            950,
        )
    },
    ItemDef {
        heal: Some(25),
        ..item(
            "bandage",
            "包帯",
            "巻くとHPが回復する",
            ItemCategory::Crafted,
            600,
        )
    },
    item(
        "toolbox",
        "鉄の道具箱",
        "鉄と木の実用品",
        ItemCategory::Crafted,
        850,
    ),
    ItemDef {
        facility: Some(true),
        ..item(
            "tent",
            "テント",
            "布と木の野営道具",
            ItemCategory::Crafted,
            1100,
        )
    },
    item(
        "accessory",
        "金のアクセサリー",
        "金とガラスの装飾品",
        ItemCategory::Crafted,
        1400,
    ),
    ItemDef {
        hunger: Some(100),
        heal: Some(20),
        ..item(
            "special_course",
            "特上コース料理",
            "定食を超える一品",
            ItemCategory::Crafted,
            1300,
        )
    },
    item(
        "guard_charm",
        "防犯チャーム",
        "持っていると steal されなくなる",
        ItemCategory::Special,
        2000,
    ),
    item(
        "thief_mask",
        "怪盗マスク",
        "持っていると steal の成功率が上がる",
        ItemCategory::Special,
        2000,
    ),
    item(
        "star_shard",
        "星の欠片",
        "合成のレア結果でたまに手に入る",
        ItemCategory::Special,
        3000,
    ),
    item(
        "crown",
        "王冠",
        "最高峰の合成品",
        ItemCategory::Special,
        5000,
    ),
    ItemDef {
        tool: Some(ToolKind::Axe),
        tier: Some(1),
        durability: Some(60),
        ..item(
            "wooden_axe",
            "木の斧",
            "木を伐る道具",
            ItemCategory::Tool,
            600,
        )
    },
    ItemDef {
        tool: Some(ToolKind::Axe),
        tier: Some(2),
        durability: Some(130),
        ..item(
            "stone_axe",
            "石の斧",
            "木を伐る道具",
            ItemCategory::Tool,
            1100,
        )
    },
    ItemDef {
        tool: Some(ToolKind::Axe),
        tier: Some(3),
        durability: Some(250),
        ..item(
            "iron_axe",
            "鉄の斧",
            "木を伐る道具",
            ItemCategory::Tool,
            2200,
        )
    },
    ItemDef {
        tool: Some(ToolKind::Pickaxe),
        tier: Some(1),
        durability: Some(60),
        ..item(
            "wooden_pickaxe",
            "木のツルハシ",
            "岩を掘る道具",
            ItemCategory::Tool,
            600,
        )
    },
    ItemDef {
        tool: Some(ToolKind::Pickaxe),
        tier: Some(2),
        durability: Some(130),
        ..item(
            "stone_pickaxe",
            "石のツルハシ",
            "岩を掘る道具",
            ItemCategory::Tool,
            1100,
        )
    },
    ItemDef {
        tool: Some(ToolKind::Pickaxe),
        tier: Some(3),
        durability: Some(250),
        ..item(
            "iron_pickaxe",
            "鉄のツルハシ",
            "岩を掘る道具",
            ItemCategory::Tool,
            2200,
        )
    },
    ItemDef {
        tool: Some(ToolKind::Sword),
        tier: Some(1),
        durability: Some(60),
        ..item(
            "wooden_sword",
            "木の剣",
            "戦う道具",
            ItemCategory::Tool,
            600,
        )
    },
    ItemDef {
        tool: Some(ToolKind::Sword),
        tier: Some(2),
        durability: Some(130),
        ..item(
            "stone_sword",
            "石の剣",
            "戦う道具",
            ItemCategory::Tool,
            1100,
        )
    },
    ItemDef {
        tool: Some(ToolKind::Sword),
        tier: Some(3),
        durability: Some(250),
        ..item("iron_sword", "鉄の剣", "戦う道具", ItemCategory::Tool, 2200)
    },
    ItemDef {
        tool: Some(ToolKind::Hoe),
        tier: Some(1),
        durability: Some(60),
        ..item(
            "wooden_hoe",
            "木のクワ",
            "地面を耕す道具",
            ItemCategory::Tool,
            600,
        )
    },
    ItemDef {
        tool: Some(ToolKind::Hoe),
        tier: Some(2),
        durability: Some(130),
        ..item(
            "stone_hoe",
            "石のクワ",
            "地面を耕す道具",
            ItemCategory::Tool,
            1100,
        )
    },
    ItemDef {
        tool: Some(ToolKind::Hoe),
        tier: Some(3),
        durability: Some(250),
        ..item(
            "iron_hoe",
            "鉄のクワ",
            "地面を耕す道具",
            ItemCategory::Tool,
            2200,
        )
    },
    ItemDef {
        durability: Some(5),
        ..item(
            "dirt_block",
            "土ブロック",
            "置ける土",
            ItemCategory::Block,
            40,
        )
    },
    ItemDef {
        durability: Some(5),
        ..item(
            "sand_block",
            "砂ブロック",
            "置ける砂",
            ItemCategory::Block,
            40,
        )
    },
    ItemDef {
        durability: Some(5),
        ..item(
            "snow_block",
            "雪ブロック",
            "置ける雪",
            ItemCategory::Block,
            40,
        )
    },
    ItemDef {
        durability: Some(6),
        ..item(
            "mud_block",
            "泥ブロック",
            "置ける泥",
            ItemCategory::Block,
            50,
        )
    },
    ItemDef {
        durability: Some(8),
        ..item(
            "grass_block",
            "草ブロック",
            "置ける草地",
            ItemCategory::Block,
            60,
        )
    },
    ItemDef {
        durability: Some(8),
        ..item(
            "gravel_block",
            "砂利ブロック",
            "置ける砂利",
            ItemCategory::Block,
            50,
        )
    },
    ItemDef {
        durability: Some(8),
        ..item(
            "moss_block",
            "苔ブロック",
            "置ける苔",
            ItemCategory::Block,
            80,
        )
    },
    ItemDef {
        durability: Some(10),
        ..item(
            "clay_block",
            "粘土ブロック",
            "置ける粘土",
            ItemCategory::Block,
            80,
        )
    },
    ItemDef {
        durability: Some(12),
        ..item(
            "packed_snow_block",
            "圧雪ブロック",
            "固めた雪",
            ItemCategory::Block,
            80,
        )
    },
    ItemDef {
        durability: Some(12),
        ..item(
            "wool_block",
            "羊毛ブロック",
            "柔らかい塊",
            ItemCategory::Block,
            580,
        )
    },
    ItemDef {
        durability: Some(10),
        ..item(
            "hay_bale",
            "干し草ブロック",
            "干し草の束",
            ItemCategory::Block,
            450,
        )
    },
    ItemDef {
        durability: Some(15),
        ..item(
            "ice_block",
            "氷ブロック",
            "置ける氷",
            ItemCategory::Block,
            120,
        )
    },
    ItemDef {
        durability: Some(15),
        ..item(
            "charcoal_block",
            "木炭ブロック",
            "木炭の塊",
            ItemCategory::Block,
            720,
        )
    },
    ItemDef {
        durability: Some(18),
        ..item(
            "bamboo_block",
            "竹ブロック",
            "竹を束ねた塊",
            ItemCategory::Block,
            140,
        )
    },
    ItemDef {
        durability: Some(20),
        ..item(
            "planks_block",
            "板材ブロック",
            "木の板",
            ItemCategory::Block,
            300,
        )
    },
    ItemDef {
        durability: Some(25),
        ..item(
            "oak_log",
            "オークの原木",
            "置ける原木",
            ItemCategory::Block,
            120,
        )
    },
    ItemDef {
        durability: Some(25),
        ..item(
            "pine_log",
            "松の原木",
            "置ける原木",
            ItemCategory::Block,
            120,
        )
    },
    ItemDef {
        durability: Some(25),
        ..item(
            "birch_log",
            "白樺の原木",
            "置ける原木",
            ItemCategory::Block,
            120,
        )
    },
    ItemDef {
        durability: Some(25),
        ..item(
            "bone_block",
            "骨ブロック",
            "骨の塊",
            ItemCategory::Block,
            1000,
        )
    },
    ItemDef {
        durability: Some(35),
        ..item(
            "sandstone_block",
            "砂岩ブロック",
            "置ける砂岩",
            ItemCategory::Block,
            200,
        )
    },
    ItemDef {
        durability: Some(40),
        ..item(
            "stone_block",
            "石ブロック",
            "置ける石",
            ItemCategory::Block,
            160,
        )
    },
    ItemDef {
        durability: Some(45),
        ..item(
            "cobblestone_block",
            "丸石ブロック",
            "丸石の塊",
            ItemCategory::Block,
            180,
        )
    },
    ItemDef {
        durability: Some(55),
        mine_tool: Some(ToolKind::Pickaxe),
        ..item(
            "brick_block",
            "レンガブロック",
            "焼いたレンガ",
            ItemCategory::Block,
            450,
        )
    },
    ItemDef {
        durability: Some(60),
        mine_tool: Some(ToolKind::Pickaxe),
        ..item(
            "stone_brick_block",
            "石レンガブロック",
            "石を組んだ塊",
            ItemCategory::Block,
            560,
        )
    },
    ItemDef {
        durability: Some(10),
        ..item(
            "glass_block",
            "ガラスブロック",
            "透明な塊（脆い）",
            ItemCategory::Block,
            650,
        )
    },
    ItemDef {
        durability: Some(30),
        ..item(
            "glowstone_block",
            "発光石ブロック",
            "淡く光る石",
            ItemCategory::Block,
            450,
        )
    },
    ItemDef {
        durability: Some(30),
        ..item(
            "bookshelf_block",
            "本棚ブロック",
            "本の詰まった棚",
            ItemCategory::Block,
            400,
        )
    },
    ItemDef {
        durability: Some(15),
        ..item(
            "slime_block",
            "スライムブロック",
            "弾む塊",
            ItemCategory::Block,
            400,
        )
    },
    ItemDef {
        durability: Some(80),
        mine_tool: Some(ToolKind::Pickaxe),
        ..item(
            "crystal_block",
            "水晶ブロック",
            "水晶の塊",
            ItemCategory::Block,
            900,
        )
    },
    ItemDef {
        durability: Some(100),
        mine_tool: Some(ToolKind::Pickaxe),
        ..item(
            "gold_block",
            "金ブロック",
            "金の塊",
            ItemCategory::Block,
            1200,
        )
    },
    ItemDef {
        durability: Some(120),
        mine_tool: Some(ToolKind::Pickaxe),
        ..item(
            "iron_block",
            "鉄ブロック",
            "鉄の塊",
            ItemCategory::Block,
            800,
        )
    },
    ItemDef {
        durability: Some(300),
        mine_tool: Some(ToolKind::Pickaxe),
        ..item(
            "obsidian_block",
            "黒曜石ブロック",
            "非常に硬い塊",
            ItemCategory::Block,
            1500,
        )
    },
    ItemDef {
        durability: Some(200),
        mine_tool: Some(ToolKind::Pickaxe),
        ..item(
            "mithril_block",
            "ミスリルブロック",
            "希少金属の塊",
            ItemCategory::Block,
            3000,
        )
    },
    item("stick", "棒", "道具の柄になる", ItemCategory::Material, 40),
    item(
        "fiber",
        "繊維",
        "草から取れる素材",
        ItemCategory::Material,
        60,
    ),
    item(
        "clay",
        "粘土",
        "焼くとレンガになる",
        ItemCategory::Material,
        60,
    ),
    item("paper", "紙", "本や記録の素材", ItemCategory::Material, 70),
    item(
        "string",
        "糸",
        "繊維を撚った素材",
        ItemCategory::Material,
        80,
    ),
    item(
        "bamboo",
        "竹",
        "軽くて丈夫な素材",
        ItemCategory::Material,
        90,
    ),
    item(
        "charcoal",
        "木炭",
        "燃料になる素材",
        ItemCategory::Material,
        100,
    ),
    item("feather", "羽根", "軽い素材", ItemCategory::Material, 100),
    item("bone", "骨", "硬い素材", ItemCategory::Material, 140),
    item("slime", "スライム", "粘る素材", ItemCategory::Material, 220),
    item(
        "mystery_lump",
        "なぞの塊",
        "合成で生まれた正体不明の塊",
        ItemCategory::Material,
        50,
    ),
    item("leather", "革", "丈夫な素材", ItemCategory::Material, 240),
    item(
        "iron_ingot",
        "鉄インゴット",
        "精錬した鉄",
        ItemCategory::Material,
        340,
    ),
    item(
        "gold_ingot",
        "金インゴット",
        "精錬した金",
        ItemCategory::Material,
        950,
    ),
    item(
        "wheat_seed",
        "小麦の種",
        "畑に植える種",
        ItemCategory::Seed,
        60,
    ),
    item(
        "carrot_seed",
        "ニンジンの種",
        "畑に植える種",
        ItemCategory::Seed,
        80,
    ),
    item(
        "potato_seed",
        "ジャガイモの種",
        "畑に植える種芋",
        ItemCategory::Seed,
        80,
    ),
    item(
        "cabbage_seed",
        "キャベツの種",
        "畑に植える種",
        ItemCategory::Seed,
        80,
    ),
    item(
        "strawberry_seed",
        "イチゴの種",
        "畑に植える種",
        ItemCategory::Seed,
        120,
    ),
    item(
        "tomato_seed",
        "トマトの種",
        "畑に植える種",
        ItemCategory::Seed,
        120,
    ),
    item(
        "corn_seed",
        "トウモロコシの種",
        "畑に植える種",
        ItemCategory::Seed,
        120,
    ),
    item(
        "rice_seed",
        "米の種",
        "畑に植える種もみ",
        ItemCategory::Seed,
        120,
    ),
    item(
        "pumpkin_seed",
        "カボチャの種",
        "畑に植える種",
        ItemCategory::Seed,
        160,
    ),
    item(
        "melon_seed",
        "メロンの種",
        "畑に植える種",
        ItemCategory::Seed,
        180,
    ),
    ItemDef {
        hunger: Some(12),
        ..item(
            "carrot",
            "ニンジン",
            "収穫した作物",
            ItemCategory::Crop,
            100,
        )
    },
    ItemDef {
        hunger: Some(12),
        ..item(
            "potato",
            "ジャガイモ",
            "収穫した作物",
            ItemCategory::Crop,
            100,
        )
    },
    ItemDef {
        hunger: Some(8),
        ..item(
            "cabbage",
            "キャベツ",
            "収穫した作物",
            ItemCategory::Crop,
            100,
        )
    },
    ItemDef {
        hunger: Some(5),
        ..item("rice", "米", "収穫した作物", ItemCategory::Crop, 120)
    },
    ItemDef {
        hunger: Some(8),
        ..item("tomato", "トマト", "収穫した作物", ItemCategory::Crop, 120)
    },
    ItemDef {
        hunger: Some(10),
        ..item(
            "corn",
            "トウモロコシ",
            "収穫した作物",
            ItemCategory::Crop,
            140,
        )
    },
    ItemDef {
        hunger: Some(15),
        ..item(
            "strawberry",
            "イチゴ",
            "収穫した作物",
            ItemCategory::Crop,
            160,
        )
    },
    ItemDef {
        hunger: Some(6),
        ..item(
            "pumpkin",
            "カボチャ",
            "収穫した作物",
            ItemCategory::Crop,
            280,
        )
    },
    ItemDef {
        hunger: Some(8),
        ..item("melon", "メロン", "収穫した作物", ItemCategory::Crop, 340)
    },
    ItemDef {
        hunger: Some(25),
        ..item(
            "grilled_corn",
            "焼きトウモロコシ",
            "香ばしい一本",
            ItemCategory::Food,
            260,
        )
    },
    ItemDef {
        hunger: Some(40),
        ..item(
            "corn_soup",
            "コーンスープ",
            "温かいスープ",
            ItemCategory::Food,
            500,
        )
    },
    ItemDef {
        hunger: Some(35),
        ..item("salad", "サラダ", "畑の盛り合わせ", ItemCategory::Food, 560)
    },
    ItemDef {
        hunger: Some(50),
        ..item(
            "pumpkin_pie",
            "パンプキンパイ",
            "甘い焼き菓子",
            ItemCategory::Food,
            600,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "bench",
            "ベンチ",
            "座れる家具",
            ItemCategory::Furniture,
            300,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item("chair", "椅子", "座れる家具", ItemCategory::Furniture, 300)
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "sign_board",
            "看板",
            "目印の板",
            ItemCategory::Furniture,
            350,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "hedge",
            "生け垣",
            "緑の仕切り",
            ItemCategory::Furniture,
            350,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "planter",
            "プランター",
            "花を植える箱",
            ItemCategory::Furniture,
            380,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item("barrel", "樽", "物を入れる樽", ItemCategory::Furniture, 450)
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "crate",
            "木箱",
            "物を入れる箱",
            ItemCategory::Furniture,
            450,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "fence_wood",
            "木の柵",
            "区切りの柵",
            ItemCategory::Furniture,
            450,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item("lamp", "ランプ", "明かり", ItemCategory::Furniture, 500)
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "item_shelf",
            "棚",
            "物を並べる棚",
            ItemCategory::Furniture,
            550,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "table_round",
            "丸テーブル",
            "囲める机",
            ItemCategory::Furniture,
            600,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "tapestry",
            "タペストリー",
            "壁に掛ける布",
            ItemCategory::Furniture,
            750,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "bookshelf",
            "本棚",
            "本を収める棚",
            ItemCategory::Furniture,
            700,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "sofa",
            "ソファ",
            "くつろぐ家具",
            ItemCategory::Furniture,
            1200,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "piano",
            "ピアノ",
            "大きな楽器",
            ItemCategory::Furniture,
            2000,
        )
    },
    ItemDef {
        tool: Some(ToolKind::Axe),
        tier: Some(4),
        durability: Some(500),
        ..item(
            "mithril_axe",
            "ミスリルの斧",
            "木を伐る道具",
            ItemCategory::Tool,
            8500,
        )
    },
    ItemDef {
        tool: Some(ToolKind::Pickaxe),
        tier: Some(4),
        durability: Some(500),
        ..item(
            "mithril_pickaxe",
            "ミスリルのツルハシ",
            "岩を掘る道具",
            ItemCategory::Tool,
            8500,
        )
    },
    ItemDef {
        tool: Some(ToolKind::Sword),
        tier: Some(4),
        durability: Some(500),
        ..item(
            "mithril_sword",
            "ミスリルの剣",
            "戦う道具",
            ItemCategory::Tool,
            8500,
        )
    },
    ItemDef {
        tool: Some(ToolKind::Hoe),
        tier: Some(4),
        durability: Some(500),
        ..item(
            "mithril_hoe",
            "ミスリルのクワ",
            "地面を耕す道具",
            ItemCategory::Tool,
            8500,
        )
    },
    item(
        "explorer_compass",
        "開拓のコンパス",
        "最も近い洞窟とダンジョンの方向を示す",
        ItemCategory::Tool,
        10000,
    ),
    item(
        "copper_ore",
        "銅鉱石",
        "金属の素材",
        ItemCategory::Material,
        180,
    ),
    item(
        "copper_ingot",
        "銅インゴット",
        "精錬した銅",
        ItemCategory::Material,
        300,
    ),
    item(
        "coal",
        "石炭",
        "燃料になる素材",
        ItemCategory::Material,
        120,
    ),
    item(
        "flint",
        "火打石",
        "火を起こす素材",
        ItemCategory::Material,
        90,
    ),
    item(
        "sulfur",
        "硫黄",
        "洞窟で取れる素材",
        ItemCategory::Material,
        260,
    ),
    item("salt", "塩", "料理の素材", ItemCategory::Material, 70),
    item("ruby", "ルビー", "赤い宝石", ItemCategory::Material, 1800),
    item(
        "sapphire",
        "サファイア",
        "青い宝石",
        ItemCategory::Material,
        1800,
    ),
    item(
        "emerald",
        "エメラルド",
        "緑の宝石",
        ItemCategory::Material,
        2000,
    ),
    item(
        "diamond",
        "ダイヤモンド",
        "最も硬い宝石",
        ItemCategory::Material,
        2600,
    ),
    item(
        "pearl",
        "真珠",
        "水辺で取れる宝石",
        ItemCategory::Material,
        900,
    ),
    item("honey", "はちみつ", "甘い素材", ItemCategory::Material, 280),
    item(
        "beeswax",
        "ミツロウ",
        "巣から取れる素材",
        ItemCategory::Material,
        200,
    ),
    item("flower", "花", "野に咲く花", ItemCategory::Material, 80),
    ItemDef {
        durability: Some(90),
        mine_tool: Some(ToolKind::Pickaxe),
        ..item(
            "copper_block",
            "銅ブロック",
            "銅の塊",
            ItemCategory::Block,
            2300,
        )
    },
    ItemDef {
        durability: Some(20),
        ..item(
            "coal_block",
            "石炭ブロック",
            "石炭の塊",
            ItemCategory::Block,
            950,
        )
    },
    ItemDef {
        durability: Some(999),
        mine_tool: Some(ToolKind::Pickaxe),
        ..item(
            "bedrock_block",
            "岩盤ブロック",
            "ほぼ壊れない塊",
            ItemCategory::Block,
            4000,
        )
    },
    ItemDef {
        durability: Some(8),
        ..item(
            "cactus_block",
            "サボテンブロック",
            "置けるサボテン",
            ItemCategory::Block,
            140,
        )
    },
    ItemDef {
        durability: Some(4),
        ..item(
            "leaves_block",
            "葉ブロック",
            "葉の塊",
            ItemCategory::Block,
            60,
        )
    },
    ItemDef {
        durability: Some(150),
        mine_tool: Some(ToolKind::Pickaxe),
        ..item(
            "diamond_block",
            "ダイヤブロック",
            "ダイヤの塊",
            ItemCategory::Block,
            19000,
        )
    },
    ItemDef {
        durability: Some(130),
        mine_tool: Some(ToolKind::Pickaxe),
        ..item(
            "emerald_block",
            "エメラルドブロック",
            "エメラルドの塊",
            ItemCategory::Block,
            14500,
        )
    },
    ItemDef {
        durability: Some(120),
        mine_tool: Some(ToolKind::Pickaxe),
        ..item(
            "ruby_block",
            "ルビーブロック",
            "ルビーの塊",
            ItemCategory::Block,
            13000,
        )
    },
    ItemDef {
        durability: Some(120),
        mine_tool: Some(ToolKind::Pickaxe),
        ..item(
            "sapphire_block",
            "サファイアブロック",
            "サファイアの塊",
            ItemCategory::Block,
            13000,
        )
    },
    ItemDef {
        durability: Some(40),
        ..item(
            "magma_block",
            "マグマブロック",
            "熱く光る塊",
            ItemCategory::Block,
            700,
        )
    },
    ItemDef {
        durability: Some(10),
        ..item(
            "honey_block",
            "はちみつブロック",
            "はちみつの塊",
            ItemCategory::Block,
            2100,
        )
    },
    ItemDef {
        durability: Some(10),
        ..item(
            "mushroom_block",
            "キノコブロック",
            "キノコの塊",
            ItemCategory::Block,
            950,
        )
    },
    ItemDef {
        durability: Some(6),
        ..item(
            "path_block",
            "小道ブロック",
            "踏み固めた道",
            ItemCategory::Block,
            60,
        )
    },
    ItemDef {
        durability: Some(10),
        ..item(
            "rail",
            "線路",
            "つなげると線路ワープと補給が効く",
            ItemCategory::Block,
            400,
        )
    },
    ItemDef {
        durability: Some(6),
        ..item(
            "flower_block",
            "花壇ブロック",
            "花の咲く塊",
            ItemCategory::Block,
            160,
        )
    },
    ItemDef {
        durability: Some(12),
        ..item(
            "pumpkin_block",
            "カボチャブロック",
            "カボチャの塊",
            ItemCategory::Block,
            400,
        )
    },
    ItemDef {
        durability: Some(12),
        ..item(
            "melon_block",
            "メロンブロック",
            "メロンの塊",
            ItemCategory::Block,
            480,
        )
    },
    ItemDef {
        hunger: Some(5),
        ..item(
            "egg",
            "たまご",
            "そのままでも食べられる",
            ItemCategory::Food,
            90,
        )
    },
    ItemDef {
        hunger: Some(5),
        ..item(
            "raw_meat",
            "生肉",
            "焼くとおいしい素材",
            ItemCategory::Food,
            140,
        )
    },
    ItemDef {
        hunger: Some(8),
        ..item(
            "mushroom",
            "キノコ",
            "森で取れる食材",
            ItemCategory::Food,
            120,
        )
    },
    ItemDef {
        hunger: Some(12),
        ..item("apple", "りんご", "木になる果物", ItemCategory::Food, 140)
    },
    ItemDef {
        hunger: Some(10),
        ..item(
            "berry",
            "木の実",
            "茂みで取れる果物",
            ItemCategory::Food,
            110,
        )
    },
    ItemDef {
        hunger: Some(15),
        ..item(
            "fish",
            "サカナ",
            "水辺で取れる食材",
            ItemCategory::Food,
            160,
        )
    },
    ItemDef {
        hunger: Some(18),
        ..item(
            "cookie",
            "クッキー",
            "甘い焼き菓子",
            ItemCategory::Food,
            750,
        )
    },
    ItemDef {
        hunger: Some(40),
        heal: Some(6),
        ..item(
            "grilled_meat",
            "焼き肉",
            "焼いた肉",
            ItemCategory::Food,
            380,
        )
    },
    ItemDef {
        hunger: Some(30),
        ..item(
            "grilled_fish",
            "焼き魚",
            "焼いた魚",
            ItemCategory::Food,
            300,
        )
    },
    ItemDef {
        hunger: Some(35),
        ..item(
            "omelette",
            "オムレツ",
            "たまご料理",
            ItemCategory::Food,
            320,
        )
    },
    ItemDef {
        hunger: Some(25),
        ..item(
            "baked_potato",
            "ベイクドポテト",
            "焼いたジャガイモ",
            ItemCategory::Food,
            200,
        )
    },
    ItemDef {
        hunger: Some(65),
        heal: Some(10),
        buff: Some(("warm", 10)),
        ..item(
            "stew",
            "シチュー",
            "具だくさんの煮込み",
            ItemCategory::Food,
            700,
        )
    },
    item(
        "onion_seed",
        "タマネギの種",
        "畑に植える種",
        ItemCategory::Seed,
        80,
    ),
    item(
        "soybean_seed",
        "大豆の種",
        "畑に植える種",
        ItemCategory::Seed,
        80,
    ),
    item(
        "cucumber_seed",
        "キュウリの種",
        "畑に植える種",
        ItemCategory::Seed,
        100,
    ),
    item(
        "eggplant_seed",
        "ナスの種",
        "畑に植える種",
        ItemCategory::Seed,
        100,
    ),
    item(
        "sweet_potato_seed",
        "サツマイモの種",
        "畑に植える種芋",
        ItemCategory::Seed,
        100,
    ),
    item(
        "pepper_seed",
        "ピーマンの種",
        "畑に植える種",
        ItemCategory::Seed,
        120,
    ),
    item(
        "grape_seed",
        "ブドウの種",
        "畑に植える種",
        ItemCategory::Seed,
        160,
    ),
    item(
        "turnip_seed",
        "カブの種",
        "畑に植える種",
        ItemCategory::Seed,
        80,
    ),
    ItemDef {
        hunger: Some(6),
        ..item("onion", "タマネギ", "収穫した作物", ItemCategory::Crop, 100)
    },
    ItemDef {
        hunger: Some(8),
        ..item("soybean", "大豆", "収穫した作物", ItemCategory::Crop, 100)
    },
    ItemDef {
        hunger: Some(8),
        ..item(
            "cucumber",
            "キュウリ",
            "収穫した作物",
            ItemCategory::Crop,
            110,
        )
    },
    ItemDef {
        hunger: Some(8),
        ..item("eggplant", "ナス", "収穫した作物", ItemCategory::Crop, 120)
    },
    ItemDef {
        hunger: Some(14),
        ..item(
            "sweet_potato",
            "サツマイモ",
            "収穫した作物",
            ItemCategory::Crop,
            130,
        )
    },
    ItemDef {
        hunger: Some(6),
        ..item(
            "pepper",
            "ピーマン",
            "収穫した作物",
            ItemCategory::Crop,
            130,
        )
    },
    ItemDef {
        hunger: Some(14),
        ..item("grape", "ブドウ", "収穫した作物", ItemCategory::Crop, 220)
    },
    ItemDef {
        hunger: Some(8),
        ..item("turnip", "カブ", "収穫した作物", ItemCategory::Crop, 100)
    },
    item(
        "rope",
        "ロープ",
        "糸を編んだ実用品",
        ItemCategory::Crafted,
        320,
    ),
    item(
        "stone_statue",
        "石像",
        "石を彫った像",
        ItemCategory::Crafted,
        900,
    ),
    item(
        "flower_wreath",
        "花冠",
        "花を編んだ飾り",
        ItemCategory::Crafted,
        580,
    ),
    item(
        "embroidered_cloth",
        "刺繍布",
        "花を刺繍した布",
        ItemCategory::Crafted,
        850,
    ),
    item(
        "gem_ring",
        "宝石の指輪",
        "金と宝石の指輪",
        ItemCategory::Crafted,
        5100,
    ),
    item(
        "pearl_necklace",
        "真珠のネックレス",
        "真珠をつないだ首飾り",
        ItemCategory::Crafted,
        5200,
    ),
    ItemDef {
        hunger: Some(20),
        ..item(
            "honey_candy",
            "はちみつ飴",
            "甘い飴",
            ItemCategory::Crafted,
            1050,
        )
    },
    item(
        "ancient_coin",
        "古代のコイン",
        "遺跡で見つかる古い硬貨",
        ItemCategory::Special,
        2400,
    ),
    item(
        "ancient_relic",
        "古代の遺物",
        "遺跡の奥に眠る遺物",
        ItemCategory::Special,
        4200,
    ),
    item(
        "dragon_scale",
        "竜のうろこ",
        "強敵が落とす希少なうろこ",
        ItemCategory::Special,
        3800,
    ),
    item(
        "ghost_tear",
        "幽霊の涙",
        "ダンジョンで見つかる雫",
        ItemCategory::Special,
        3000,
    ),
    item(
        "golden_key",
        "金の鍵",
        "宝箱を開ける鍵",
        ItemCategory::Special,
        3500,
    ),
    item(
        "dungeon_key",
        "ダンジョンの鍵",
        "ダンジョンの扉を開ける鍵",
        ItemCategory::Special,
        1500,
    ),
    item(
        "star_map",
        "星の地図",
        "星の位置を記した古地図",
        ItemCategory::Special,
        2800,
    ),
    ItemDef {
        facility: Some(true),
        ..item(
            "workbench",
            "作業台",
            "合成をする台",
            ItemCategory::Furniture,
            800,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "smithing_table",
            "鍛冶台",
            "道具を鍛える台",
            ItemCategory::Furniture,
            1600,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "furnace",
            "かまど",
            "精錬をするかまど",
            ItemCategory::Furniture,
            1200,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "anvil",
            "金床",
            "金属を打つ台",
            ItemCategory::Furniture,
            1800,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "storage_chest",
            "収納箱",
            "物をしまう箱",
            ItemCategory::Furniture,
            700,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item("bed", "ベッド", "休める家具", ItemCategory::Furniture, 1050)
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "torch",
            "松明",
            "周りを照らす明かり",
            ItemCategory::Furniture,
            150,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "campfire",
            "焚き火",
            "調理と明かりの火",
            ItemCategory::Furniture,
            680,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "well",
            "井戸",
            "水を汲む施設",
            ItemCategory::Furniture,
            1500,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "loom",
            "織り機",
            "布を織る機械",
            ItemCategory::Furniture,
            1100,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "cooking_pot",
            "調理鍋",
            "煮込み料理の鍋",
            ItemCategory::Furniture,
            950,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "auto_harvester",
            "自動収穫機",
            "隣の畑が育ったら収穫する機械",
            ItemCategory::Furniture,
            8000,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "flower_pot",
            "植木鉢",
            "花を植える鉢",
            ItemCategory::Furniture,
            250,
        )
    },
    ItemDef {
        durability: Some(25),
        ..item(
            "sakura_log",
            "桜の原木",
            "置ける原木",
            ItemCategory::Block,
            140,
        )
    },
    ItemDef {
        durability: Some(28),
        ..item(
            "dark_log",
            "黒木の原木",
            "置ける原木",
            ItemCategory::Block,
            140,
        )
    },
    ItemDef {
        durability: Some(40),
        ..item(
            "mossy_stone_block",
            "苔石ブロック",
            "苔むした石",
            ItemCategory::Block,
            420,
        )
    },
    ItemDef {
        durability: Some(30),
        ..item(
            "cracked_stone_block",
            "ひび石ブロック",
            "ひびの入った石",
            ItemCategory::Block,
            140,
        )
    },
    ItemDef {
        durability: Some(35),
        ..item(
            "sand_brick_block",
            "砂レンガブロック",
            "砂を固めたレンガ",
            ItemCategory::Block,
            320,
        )
    },
    ItemDef {
        durability: Some(32),
        ..item(
            "mud_brick_block",
            "泥レンガブロック",
            "泥を焼いたレンガ",
            ItemCategory::Block,
            400,
        )
    },
    ItemDef {
        durability: Some(18),
        ..item(
            "snow_brick_block",
            "雪レンガブロック",
            "雪を固めたレンガ",
            ItemCategory::Block,
            320,
        )
    },
    ItemDef {
        durability: Some(12),
        ..item(
            "red_block",
            "赤ブロック",
            "赤く染めた塊",
            ItemCategory::Block,
            1250,
        )
    },
    ItemDef {
        durability: Some(12),
        ..item(
            "blue_block",
            "青ブロック",
            "青く染めた塊",
            ItemCategory::Block,
            4400,
        )
    },
    ItemDef {
        durability: Some(12),
        ..item(
            "green_block",
            "緑ブロック",
            "緑に染めた塊",
            ItemCategory::Block,
            4800,
        )
    },
    ItemDef {
        durability: Some(12),
        ..item(
            "white_block",
            "白ブロック",
            "白く染めた塊",
            ItemCategory::Block,
            1250,
        )
    },
    ItemDef {
        durability: Some(12),
        ..item(
            "black_block",
            "黒ブロック",
            "黒く染めた塊",
            ItemCategory::Block,
            1350,
        )
    },
    item("silk", "絹", "なめらかな素材", ItemCategory::Material, 360),
    item(
        "ceramic",
        "陶器",
        "焼き物の素材",
        ItemCategory::Material,
        220,
    ),
    item(
        "gunpowder",
        "火薬",
        "硫黄と石炭の粉",
        ItemCategory::Material,
        720,
    ),
    item("milk", "ミルク", "料理の素材", ItemCategory::Material, 120),
    item(
        "chili_seed",
        "トウガラシの種",
        "畑に植える種",
        ItemCategory::Seed,
        120,
    ),
    item(
        "lettuce_seed",
        "レタスの種",
        "畑に植える種",
        ItemCategory::Seed,
        80,
    ),
    item(
        "radish_seed",
        "大根の種",
        "畑に植える種",
        ItemCategory::Seed,
        80,
    ),
    item(
        "spinach_seed",
        "ホウレンソウの種",
        "畑に植える種",
        ItemCategory::Seed,
        100,
    ),
    ItemDef {
        hunger: Some(4),
        ..item(
            "chili",
            "トウガラシ",
            "収穫した作物",
            ItemCategory::Crop,
            140,
        )
    },
    ItemDef {
        hunger: Some(8),
        ..item("lettuce", "レタス", "収穫した作物", ItemCategory::Crop, 100)
    },
    ItemDef {
        hunger: Some(10),
        ..item("radish", "大根", "収穫した作物", ItemCategory::Crop, 120)
    },
    ItemDef {
        hunger: Some(8),
        ..item(
            "spinach",
            "ホウレンソウ",
            "収穫した作物",
            ItemCategory::Crop,
            120,
        )
    },
    ItemDef {
        hunger: Some(42),
        ..item(
            "stir_fry",
            "野菜炒め",
            "畑の炒め物",
            ItemCategory::Food,
            620,
        )
    },
    ItemDef {
        hunger: Some(18),
        ..item("pickles", "漬物", "塩漬けの野菜", ItemCategory::Food, 350)
    },
    ItemDef {
        hunger: Some(38),
        ..item(
            "fruit_punch",
            "フルーツポンチ",
            "果物の盛り合わせ",
            ItemCategory::Food,
            880,
        )
    },
    ItemDef {
        hunger: Some(36),
        ..item(
            "veggie_soup",
            "野菜スープ",
            "温かいスープ",
            ItemCategory::Food,
            640,
        )
    },
    ItemDef {
        hunger: Some(16),
        heal: Some(5),
        cure_poison: Some(true),
        buff: Some(("alert", 5)),
        ..item(
            "honey_tea",
            "はちみつティー",
            "甘い温かい飲み物。毒も流す",
            ItemCategory::Food,
            750,
        )
    },
    ItemDef {
        hunger: Some(20),
        ..item(
            "cheese",
            "チーズ",
            "発酵した乳製品",
            ItemCategory::Food,
            460,
        )
    },
    item(
        "ceramic_vase",
        "陶器の壺",
        "焼き物の壺",
        ItemCategory::Crafted,
        1250,
    ),
    item(
        "silk_cloth",
        "絹布",
        "絹を織った布",
        ItemCategory::Crafted,
        1350,
    ),
    item(
        "painting",
        "絵画",
        "紙と花の絵",
        ItemCategory::Crafted,
        1100,
    ),
    item(
        "music_box",
        "オルゴール",
        "音の出る小箱",
        ItemCategory::Crafted,
        1500,
    ),
    item(
        "slime_core",
        "スライムコア",
        "スライムの核",
        ItemCategory::Special,
        1600,
    ),
    item(
        "wolf_fang",
        "狼の牙",
        "狼が落とす牙",
        ItemCategory::Special,
        1900,
    ),
    ItemDef {
        facility: Some(true),
        ..item(
            "stone_fence",
            "石の柵",
            "石の区切り",
            ItemCategory::Furniture,
            550,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "iron_fence",
            "鉄の柵",
            "鉄の区切り",
            ItemCategory::Furniture,
            1280,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "wooden_gate",
            "木の門",
            "出入りの門",
            ItemCategory::Furniture,
            650,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item("rug", "じゅうたん", "敷く布", ItemCategory::Furniture, 760)
    },
    item(
        "chicken_meat",
        "鶏肉",
        "焼くと食べられる",
        ItemCategory::Material,
        120,
    ),
    item(
        "spider_eye",
        "蜘蛛の目",
        "不気味な素材",
        ItemCategory::Material,
        450,
    ),
    item(
        "turtle_scute",
        "亀の甲片",
        "硬い甲羅の欠片",
        ItemCategory::Material,
        550,
    ),
    item("sugar", "砂糖", "甘味の素材", ItemCategory::Material, 100),
    ItemDef {
        durability: Some(45),
        mine_tool: Some(ToolKind::Pickaxe),
        ..item(
            "coal_ore_block",
            "石炭鉱石ブロック",
            "石炭を含む塊",
            ItemCategory::Block,
            200,
        )
    },
    ItemDef {
        durability: Some(50),
        mine_tool: Some(ToolKind::Pickaxe),
        ..item(
            "copper_ore_block",
            "銅鉱石ブロック",
            "銅を含む塊",
            ItemCategory::Block,
            300,
        )
    },
    ItemDef {
        durability: Some(55),
        mine_tool: Some(ToolKind::Pickaxe),
        ..item(
            "iron_ore_block",
            "鉄鉱石ブロック",
            "鉄を含む塊",
            ItemCategory::Block,
            400,
        )
    },
    ItemDef {
        durability: Some(60),
        mine_tool: Some(ToolKind::Pickaxe),
        ..item(
            "gold_ore_block",
            "金鉱石ブロック",
            "金を含む塊",
            ItemCategory::Block,
            900,
        )
    },
    ItemDef {
        durability: Some(90),
        mine_tool: Some(ToolKind::Pickaxe),
        ..item(
            "diamond_ore_block",
            "ダイヤ鉱石ブロック",
            "ダイヤを含む塊",
            ItemCategory::Block,
            2000,
        )
    },
    ItemDef {
        durability: Some(20),
        ..item(
            "lava_block",
            "溶岩ブロック",
            "熱い塊",
            ItemCategory::Block,
            600,
        )
    },
    ItemDef {
        durability: Some(8),
        ..item(
            "forest_floor_block",
            "森床ブロック",
            "森の地面",
            ItemCategory::Block,
            60,
        )
    },
    ItemDef {
        durability: Some(25),
        ..item(
            "autumn_log",
            "紅葉の原木",
            "置ける原木",
            ItemCategory::Block,
            140,
        )
    },
    ItemDef {
        durability: Some(20),
        ..item(
            "dead_log",
            "枯れ木の原木",
            "置ける原木",
            ItemCategory::Block,
            100,
        )
    },
    ItemDef {
        durability: Some(25),
        ..item(
            "log_block",
            "丸太ブロック",
            "丸太の塊",
            ItemCategory::Block,
            120,
        )
    },
    ItemDef {
        durability: Some(25),
        ..item(
            "glacier_block",
            "氷河ブロック",
            "青い氷の塊",
            ItemCategory::Block,
            180,
        )
    },
    ItemDef {
        durability: Some(70),
        mine_tool: Some(ToolKind::Pickaxe),
        ..item(
            "stone_wall_block",
            "石壁ブロック",
            "組んだ石壁",
            ItemCategory::Block,
            2180,
        )
    },
    ItemDef {
        durability: Some(25),
        ..item(
            "wood_gate_block",
            "木の門ブロック",
            "木の門",
            ItemCategory::Block,
            1250,
        )
    },
    ItemDef {
        durability: Some(20),
        ..item(
            "bridge_block",
            "橋ブロック",
            "渡れる板",
            ItemCategory::Block,
            1060,
        )
    },
    ItemDef {
        durability: Some(30),
        ..item(
            "yellow_block",
            "黄ブロック",
            "色つきの塊",
            ItemCategory::Block,
            200,
        )
    },
    item(
        "daikon_seed",
        "大根の種",
        "畑に植える種",
        ItemCategory::Seed,
        80,
    ),
    item(
        "apple_seed",
        "リンゴの種",
        "畑に植える種",
        ItemCategory::Seed,
        120,
    ),
    item(
        "peach_seed",
        "桃の種",
        "畑に植える種",
        ItemCategory::Seed,
        140,
    ),
    item(
        "cotton_seed",
        "綿花の種",
        "畑に植える種",
        ItemCategory::Seed,
        100,
    ),
    ItemDef {
        hunger: Some(10),
        ..item("daikon", "大根", "収穫した作物", ItemCategory::Crop, 130)
    },
    ItemDef {
        hunger: Some(15),
        ..item("peach", "桃", "収穫した作物", ItemCategory::Crop, 220)
    },
    item("cotton", "綿花", "収穫した作物", ItemCategory::Crop, 160),
    ItemDef {
        hunger: Some(35),
        ..item(
            "cooked_meat",
            "焼き肉",
            "香ばしく焼けた肉",
            ItemCategory::Food,
            300,
        )
    },
    ItemDef {
        hunger: Some(30),
        ..item(
            "grilled_chicken",
            "焼き鶏",
            "香ばしく焼けた鶏",
            ItemCategory::Food,
            260,
        )
    },
    ItemDef {
        hunger: Some(40),
        ..item(
            "sashimi",
            "刺身盛り",
            "新鮮な切り身",
            ItemCategory::Food,
            620,
        )
    },
    ItemDef {
        hunger: Some(35),
        ..item(
            "egg_rice",
            "卵かけご飯",
            "ご飯と卵の一杯",
            ItemCategory::Food,
            420,
        )
    },
    ItemDef {
        hunger: Some(45),
        ..item(
            "honey_toast",
            "ハニートースト",
            "甘い焼きパン",
            ItemCategory::Food,
            700,
        )
    },
    ItemDef {
        hunger: Some(40),
        ..item(
            "apple_pie",
            "アップルパイ",
            "甘い焼き菓子",
            ItemCategory::Food,
            480,
        )
    },
    ItemDef {
        hunger: Some(25),
        ..item(
            "grape_juice",
            "ブドウジュース",
            "果実の飲み物",
            ItemCategory::Food,
            750,
        )
    },
    ItemDef {
        hunger: Some(25),
        ..item(
            "peach_juice",
            "桃ジュース",
            "果実の飲み物",
            ItemCategory::Food,
            820,
        )
    },
    ItemDef {
        hunger: Some(70),
        heal: Some(12),
        ..item(
            "curry",
            "カレーライス",
            "畑の実りのカレー",
            ItemCategory::Food,
            880,
        )
    },
    ItemDef {
        hunger: Some(30),
        ..item("miso_soup", "味噌汁", "温かい汁物", ItemCategory::Food, 440)
    },
    ItemDef {
        hunger: Some(30),
        ..item("tofu", "豆腐", "大豆の白い塊", ItemCategory::Food, 620)
    },
    ItemDef {
        hunger: Some(45),
        ..item(
            "fruit_salad",
            "フルーツサラダ",
            "果実の盛り合わせ",
            ItemCategory::Food,
            1020,
        )
    },
    ItemDef {
        hunger: Some(30),
        ..item(
            "roasted_sweet_potato",
            "焼き芋",
            "ほくほくの芋",
            ItemCategory::Food,
            300,
        )
    },
    ItemDef {
        hunger: Some(35),
        ..item(
            "pepper_stirfry",
            "ピーマン炒め",
            "野菜の炒め物",
            ItemCategory::Food,
            480,
        )
    },
    ItemDef {
        hunger: Some(35),
        ..item(
            "eggplant_miso",
            "ナス味噌",
            "味噌で炒めたナス",
            ItemCategory::Food,
            460,
        )
    },
    ItemDef {
        hunger: Some(20),
        ..item(
            "cotton_candy",
            "わたあめ",
            "ふわふわの菓子",
            ItemCategory::Food,
            400,
        )
    },
    ItemDef {
        hunger: Some(25),
        ..item(
            "caramel",
            "キャラメル",
            "甘い飴菓子",
            ItemCategory::Food,
            720,
        )
    },
    ItemDef {
        hunger: Some(25),
        ..item("jam", "ジャム", "果実の甘い煮詰め", ItemCategory::Food, 500)
    },
    ItemDef {
        hunger: Some(30),
        ..item(
            "dried_fruit",
            "ドライフルーツ",
            "乾かした果実",
            ItemCategory::Food,
            720,
        )
    },
    ItemDef {
        hunger: Some(35),
        ..item(
            "tomato_soup",
            "トマトスープ",
            "温かいスープ",
            ItemCategory::Food,
            480,
        )
    },
    ItemDef {
        hunger: Some(50),
        ..item(
            "melon_bread",
            "メロンパン",
            "甘い焼きパン",
            ItemCategory::Food,
            950,
        )
    },
    ItemDef {
        hunger: Some(100),
        heal: Some(20),
        ..item(
            "deluxe_meal",
            "贅沢御膳",
            "品数たっぷりの御膳",
            ItemCategory::Food,
            1150,
        )
    },
    item(
        "fishing_rod",
        "釣り竿",
        "糸を垂らす道具",
        ItemCategory::Crafted,
        340,
    ),
    item("bow", "弓", "矢を放つ道具", ItemCategory::Crafted, 340),
    item("arrow", "矢", "弓で放つ矢", ItemCategory::Crafted, 120),
    item("bucket", "バケツ", "運ぶ容器", ItemCategory::Crafted, 1300),
    item(
        "compass",
        "コンパス",
        "方角を示す道具",
        ItemCategory::Crafted,
        1000,
    ),
    item(
        "map_item",
        "地図",
        "辺りを描いた紙",
        ItemCategory::Crafted,
        420,
    ),
    item("gold_key", "金の鍵", "重い鍵", ItemCategory::Crafted, 1800),
    item("bomb", "爆弾", "危ない玉", ItemCategory::Crafted, 560),
    item(
        "dragon_charm",
        "竜鱗のお守り",
        "鱗を編んだお守り",
        ItemCategory::Crafted,
        6490,
    ),
    item(
        "ghost_lantern",
        "幽霊提灯",
        "青く光る提灯",
        ItemCategory::Crafted,
        5140,
    ),
    item(
        "spider_silk",
        "蜘蛛の糸玉",
        "粘る糸の玉",
        ItemCategory::Crafted,
        1180,
    ),
    item(
        "turtle_shield",
        "亀甲の盾",
        "甲羅の盾",
        ItemCategory::Crafted,
        2580,
    ),
    ItemDef {
        facility: Some(true),
        ..item(
            "chest_box",
            "宝箱",
            "物を入れる箱",
            ItemCategory::Furniture,
            650,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "market_stall",
            "屋台",
            "店を開く台",
            ItemCategory::Furniture,
            950,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "flag_red",
            "赤い旗",
            "目印の旗",
            ItemCategory::Furniture,
            420,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "flag_blue",
            "青い旗",
            "目印の旗",
            ItemCategory::Furniture,
            420,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item(
            "fountain",
            "噴水",
            "水の出る飾り",
            ItemCategory::Furniture,
            1300,
        )
    },
    ItemDef {
        facility: Some(true),
        ..item("stairs", "階段", "段の家具", ItemCategory::Furniture, 1180)
    },
    item("scepter", "王笏", "王の持つ笏", ItemCategory::Special, 8500),
    item(
        "tiara",
        "ティアラ",
        "宝石の髪飾り",
        ItemCategory::Special,
        5700,
    ),
    item(
        "dragon_egg",
        "竜の卵",
        "大きな卵",
        ItemCategory::Special,
        9000,
    ),
    item(
        "star_crown",
        "星の王冠",
        "星を冠した王冠",
        ItemCategory::Special,
        15500,
    ),
    item(
        "world_seed",
        "世界の種",
        "不思議な大きな種",
        ItemCategory::Special,
        6900,
    ),
    item(
        "ago_emblem",
        "アゴの紋章",
        "アゴの印の飾り",
        ItemCategory::Special,
        4800,
    ),
    item(
        "ago_token",
        "旧アゴトークン",
        "取引所で本物のアゴトークンに変換できる",
        ItemCategory::Special,
        100,
    ),
];

pub static ITEM_ICON_IDS: &[&str] = &[
    "wooden_axe",
    "stone_axe",
    "iron_axe",
    "wooden_pickaxe",
    "stone_pickaxe",
    "iron_pickaxe",
    "wooden_sword",
    "stone_sword",
    "iron_sword",
    "wooden_hoe",
    "stone_hoe",
    "iron_hoe",
    "wood",
    "stone",
    "herb",
    "cloth",
    "glass",
    "iron_ore",
    "gold_ore",
    "mithril",
    "stick",
    "fiber",
    "clay",
    "paper",
    "string",
    "bamboo",
    "charcoal",
    "feather",
    "bone",
    "slime",
    "leather",
    "iron_ingot",
    "gold_ingot",
    "dirt_block",
    "sand_block",
    "snow_block",
    "mud_block",
    "grass_block",
    "gravel_block",
    "moss_block",
    "clay_block",
    "packed_snow_block",
    "wool_block",
    "hay_bale",
    "ice_block",
    "charcoal_block",
    "bamboo_block",
    "planks_block",
    "oak_log",
    "pine_log",
    "birch_log",
    "bone_block",
    "sandstone_block",
    "stone_block",
    "cobblestone_block",
    "brick_block",
    "stone_brick_block",
    "glass_block",
    "glowstone_block",
    "bookshelf_block",
    "slime_block",
    "crystal_block",
    "gold_block",
    "iron_block",
    "obsidian_block",
    "mithril_block",
    "wheat_seed",
    "carrot_seed",
    "potato_seed",
    "cabbage_seed",
    "strawberry_seed",
    "tomato_seed",
    "corn_seed",
    "rice_seed",
    "pumpkin_seed",
    "melon_seed",
    "wheat",
    "carrot",
    "tomato",
    "strawberry",
    "melon",
    "bread",
    "energy_drink",
    "meal",
    "cake",
    "lantern",
    "blanket",
    "potion",
    "toolbox",
    "tent",
    "accessory",
    "star_shard",
    "bench",
    "chair",
    "sign_board",
    "hedge",
    "planter",
    "barrel",
    "crate",
    "fence_wood",
    "lamp",
    "item_shelf",
    "table_round",
    "tapestry",
    "bookshelf",
    "sofa",
    "piano",
    "mithril_axe",
    "mithril_pickaxe",
    "mithril_sword",
    "mithril_hoe",
    "copper_ore",
    "copper_ingot",
    "coal",
    "flint",
    "sulfur",
    "salt",
    "ruby",
    "sapphire",
    "emerald",
    "diamond",
    "pearl",
    "honey",
    "beeswax",
    "flower",
    "copper_block",
    "coal_block",
    "bedrock_block",
    "cactus_block",
    "leaves_block",
    "diamond_block",
    "emerald_block",
    "ruby_block",
    "sapphire_block",
    "magma_block",
    "honey_block",
    "mushroom_block",
    "path_block",
    "rail",
    "flower_block",
    "pumpkin_block",
    "melon_block",
    "egg",
    "raw_meat",
    "mushroom",
    "apple",
    "berry",
    "fish",
    "cookie",
    "grilled_meat",
    "grilled_fish",
    "omelette",
    "baked_potato",
    "stew",
    "onion_seed",
    "soybean_seed",
    "cucumber_seed",
    "eggplant_seed",
    "sweet_potato_seed",
    "pepper_seed",
    "grape_seed",
    "turnip_seed",
    "onion",
    "soybean",
    "cucumber",
    "eggplant",
    "sweet_potato",
    "pepper",
    "grape",
    "turnip",
    "rope",
    "stone_statue",
    "flower_wreath",
    "embroidered_cloth",
    "gem_ring",
    "pearl_necklace",
    "honey_candy",
    "ancient_coin",
    "ancient_relic",
    "dragon_scale",
    "ghost_tear",
    "golden_key",
    "dungeon_key",
    "star_map",
    "workbench",
    "smithing_table",
    "furnace",
    "anvil",
    "storage_chest",
    "bed",
    "torch",
    "campfire",
    "well",
    "loom",
    "cooking_pot",
    "flower_pot",
    "auto_harvester",
    "sakura_log",
    "dark_log",
    "mossy_stone_block",
    "cracked_stone_block",
    "sand_brick_block",
    "mud_brick_block",
    "snow_brick_block",
    "red_block",
    "blue_block",
    "green_block",
    "white_block",
    "black_block",
    "silk",
    "ceramic",
    "gunpowder",
    "milk",
    "chili_seed",
    "lettuce_seed",
    "radish_seed",
    "spinach_seed",
    "chili",
    "lettuce",
    "radish",
    "spinach",
    "stir_fry",
    "pickles",
    "fruit_punch",
    "veggie_soup",
    "honey_tea",
    "cheese",
    "ceramic_vase",
    "silk_cloth",
    "painting",
    "music_box",
    "slime_core",
    "wolf_fang",
    "stone_fence",
    "iron_fence",
    "wooden_gate",
    "rug",
    "chicken_meat",
    "spider_eye",
    "turtle_scute",
    "sugar",
    "coal_ore_block",
    "copper_ore_block",
    "iron_ore_block",
    "gold_ore_block",
    "diamond_ore_block",
    "lava_block",
    "forest_floor_block",
    "autumn_log",
    "dead_log",
    "log_block",
    "glacier_block",
    "stone_wall_block",
    "wood_gate_block",
    "bridge_block",
    "yellow_block",
    "daikon_seed",
    "apple_seed",
    "peach_seed",
    "cotton_seed",
    "daikon",
    "peach",
    "cotton",
    "cooked_meat",
    "grilled_chicken",
    "sashimi",
    "egg_rice",
    "honey_toast",
    "apple_pie",
    "grape_juice",
    "peach_juice",
    "curry",
    "miso_soup",
    "tofu",
    "fruit_salad",
    "roasted_sweet_potato",
    "pepper_stirfry",
    "eggplant_miso",
    "cotton_candy",
    "caramel",
    "jam",
    "dried_fruit",
    "tomato_soup",
    "melon_bread",
    "deluxe_meal",
    "fishing_rod",
    "bow",
    "arrow",
    "bucket",
    "water_bucket",
    "compass",
    "map_item",
    "gold_key",
    "explorer_compass",
    "bomb",
    "dragon_charm",
    "ghost_lantern",
    "spider_silk",
    "turtle_shield",
    "chest_box",
    "market_stall",
    "flag_red",
    "flag_blue",
    "fountain",
    "stairs",
    "scepter",
    "tiara",
    "dragon_egg",
    "star_crown",
    "world_seed",
    "ago_emblem",
    "ago_token",
];

pub fn item_by_id(id: &str) -> Option<&'static ItemDef> {
    ITEMS.iter().find(|i| i.id == id)
}

/// 売却価格（販売価格の6割）。
pub const SELL_RATE: f64 = 0.6;

pub fn sell_price(item: &ItemDef) -> i64 {
    ((item.price as f64 * SELL_RATE).floor() as i64).max(1)
}

/// レシピの種別。どの設置物/施設で作れるかの判定に使う（未指定は "craft"）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RecipeKind {
    Craft,
    Smelt,
    Cook,
    Weave,
}

impl RecipeKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            RecipeKind::Craft => "craft",
            RecipeKind::Smelt => "smelt",
            RecipeKind::Cook => "cook",
            RecipeKind::Weave => "weave",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Recipe {
    pub id: &'static str,
    pub inputs: &'static [(&'static str, i64)],
    pub output: &'static str,
    pub output_count: i64,
    pub kind: Option<RecipeKind>,
    /// 成功時に追加でレアアイテムが落ちる確率（0〜1）。
    pub rare_item: Option<&'static str>,
    pub rare_chance: Option<f64>,
}

impl Recipe {
    /// レシピの種別（未指定は "craft"）。
    pub fn kind(&self) -> RecipeKind {
        self.kind.unwrap_or(RecipeKind::Craft)
    }
}

pub static RECIPES: &[Recipe] = &[
    Recipe {
        id: "carving",
        inputs: &[("wood", 3)],
        output: "carving",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "lantern",
        inputs: &[("stone", 2), ("glass", 1)],
        output: "lantern",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "blanket",
        inputs: &[("cloth", 2)],
        output: "blanket",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "potion",
        inputs: &[("herb", 2), ("glass", 1)],
        output: "potion",
        output_count: 1,
        kind: None,
        rare_item: Some("star_shard"),
        rare_chance: Some(0.05),
    },
    Recipe {
        id: "antidote",
        inputs: &[("herb", 2), ("honey", 1)],
        output: "antidote",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "bandage",
        inputs: &[("cloth", 2)],
        output: "bandage",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "toolbox",
        inputs: &[("iron_ore", 2), ("wood", 1)],
        output: "toolbox",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "tent",
        inputs: &[("cloth", 3), ("wood", 2)],
        output: "tent",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "accessory",
        inputs: &[("gold_ore", 1), ("glass", 1)],
        output: "accessory",
        output_count: 1,
        kind: None,
        rare_item: Some("star_shard"),
        rare_chance: Some(0.08),
    },
    Recipe {
        id: "special_course",
        inputs: &[("meal", 1), ("wheat", 2), ("herb", 1)],
        output: "special_course",
        output_count: 1,
        kind: Some(RecipeKind::Cook),
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "bread",
        inputs: &[("wheat", 2)],
        output: "bread",
        output_count: 1,
        kind: Some(RecipeKind::Cook),
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "crown",
        inputs: &[("accessory", 1), ("mithril", 1)],
        output: "crown",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "wooden_axe",
        inputs: &[("wood", 3), ("stick", 2)],
        output: "wooden_axe",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "wooden_pickaxe",
        inputs: &[("wood", 3), ("stick", 2)],
        output: "wooden_pickaxe",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "wooden_sword",
        inputs: &[("wood", 2), ("stick", 1)],
        output: "wooden_sword",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "wooden_hoe",
        inputs: &[("wood", 2), ("stick", 2)],
        output: "wooden_hoe",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "stone_axe",
        inputs: &[("stone", 3), ("stick", 2)],
        output: "stone_axe",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "stone_pickaxe",
        inputs: &[("stone", 3), ("stick", 2)],
        output: "stone_pickaxe",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "stone_sword",
        inputs: &[("stone", 2), ("stick", 1)],
        output: "stone_sword",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "stone_hoe",
        inputs: &[("stone", 2), ("stick", 2)],
        output: "stone_hoe",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "iron_axe",
        inputs: &[("iron_ore", 3), ("stick", 2)],
        output: "iron_axe",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "iron_pickaxe",
        inputs: &[("iron_ore", 3), ("stick", 2)],
        output: "iron_pickaxe",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "iron_sword",
        inputs: &[("iron_ore", 2), ("stick", 1)],
        output: "iron_sword",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "iron_hoe",
        inputs: &[("iron_ore", 2), ("stick", 2)],
        output: "iron_hoe",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "planks_block",
        inputs: &[("wood", 2)],
        output: "planks_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "rail",
        inputs: &[("wood", 2), ("iron_ingot", 1)],
        output: "rail",
        output_count: 4,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "stone_brick_block",
        inputs: &[("stone", 4)],
        output: "stone_brick_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "brick_block",
        inputs: &[("clay", 4)],
        output: "brick_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "glass_block",
        inputs: &[("glass", 2)],
        output: "glass_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "charcoal_block",
        inputs: &[("charcoal", 4)],
        output: "charcoal_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "hay_bale",
        inputs: &[("wheat", 4)],
        output: "hay_bale",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "bone_block",
        inputs: &[("bone", 4)],
        output: "bone_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "wool_block",
        inputs: &[("cloth", 2)],
        output: "wool_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "grilled_corn",
        inputs: &[("corn", 1)],
        output: "grilled_corn",
        output_count: 1,
        kind: Some(RecipeKind::Cook),
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "corn_soup",
        inputs: &[("corn", 2)],
        output: "corn_soup",
        output_count: 1,
        kind: Some(RecipeKind::Cook),
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "salad",
        inputs: &[("cabbage", 1), ("tomato", 1), ("carrot", 1)],
        output: "salad",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "pumpkin_pie",
        inputs: &[("pumpkin", 1), ("wheat", 1)],
        output: "pumpkin_pie",
        output_count: 1,
        kind: Some(RecipeKind::Cook),
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "bench",
        inputs: &[("wood", 2)],
        output: "bench",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "chair",
        inputs: &[("wood", 2)],
        output: "chair",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "crate",
        inputs: &[("wood", 3)],
        output: "crate",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "barrel",
        inputs: &[("wood", 3)],
        output: "barrel",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "fence_wood",
        inputs: &[("wood", 2), ("stick", 2)],
        output: "fence_wood",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "sign_board",
        inputs: &[("wood", 2), ("stick", 1)],
        output: "sign_board",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "planter",
        inputs: &[("clay", 2), ("wood", 1)],
        output: "planter",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "table_round",
        inputs: &[("wood", 4)],
        output: "table_round",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "item_shelf",
        inputs: &[("wood", 3), ("stick", 2)],
        output: "item_shelf",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "bookshelf",
        inputs: &[("wood", 3), ("paper", 2)],
        output: "bookshelf",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "lamp",
        inputs: &[("glass", 1), ("charcoal", 1)],
        output: "lamp",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "hedge",
        inputs: &[("fiber", 3)],
        output: "hedge",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "sofa",
        inputs: &[("cloth", 3), ("wood", 2)],
        output: "sofa",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "tapestry",
        inputs: &[("cloth", 2), ("string", 1)],
        output: "tapestry",
        output_count: 1,
        kind: Some(RecipeKind::Weave),
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "piano",
        inputs: &[("wood", 5), ("iron_ore", 2)],
        output: "piano",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "mithril_axe",
        inputs: &[("mithril", 3), ("stick", 2)],
        output: "mithril_axe",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "mithril_pickaxe",
        inputs: &[("mithril", 3), ("stick", 2)],
        output: "mithril_pickaxe",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "mithril_sword",
        inputs: &[("mithril", 2), ("stick", 1)],
        output: "mithril_sword",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "mithril_sword_dragon",
        inputs: &[("dragon_scale", 1), ("stick", 1)],
        output: "mithril_sword",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "ghost_lantern_mithril",
        inputs: &[("ghost_tear", 1), ("mithril", 1)],
        output: "ghost_lantern",
        output_count: 2,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "mithril_hoe",
        inputs: &[("mithril", 2), ("stick", 2)],
        output: "mithril_hoe",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "copper_block",
        inputs: &[("copper_ingot", 4)],
        output: "copper_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "coal_block",
        inputs: &[("coal", 4)],
        output: "coal_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "diamond_block",
        inputs: &[("diamond", 4)],
        output: "diamond_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "emerald_block",
        inputs: &[("emerald", 4)],
        output: "emerald_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "ruby_block",
        inputs: &[("ruby", 4)],
        output: "ruby_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "sapphire_block",
        inputs: &[("sapphire", 4)],
        output: "sapphire_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "honey_block",
        inputs: &[("honey", 4)],
        output: "honey_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "mushroom_block",
        inputs: &[("mushroom", 4)],
        output: "mushroom_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "cookie",
        inputs: &[("wheat", 2), ("honey", 1)],
        output: "cookie",
        output_count: 1,
        kind: Some(RecipeKind::Cook),
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "grilled_meat",
        inputs: &[("raw_meat", 1)],
        output: "grilled_meat",
        output_count: 1,
        kind: Some(RecipeKind::Cook),
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "grilled_fish",
        inputs: &[("fish", 1)],
        output: "grilled_fish",
        output_count: 1,
        kind: Some(RecipeKind::Cook),
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "omelette",
        inputs: &[("egg", 2)],
        output: "omelette",
        output_count: 1,
        kind: Some(RecipeKind::Cook),
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "baked_potato",
        inputs: &[("potato", 1)],
        output: "baked_potato",
        output_count: 1,
        kind: Some(RecipeKind::Cook),
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "stew",
        inputs: &[("potato", 1), ("carrot", 1), ("raw_meat", 1)],
        output: "stew",
        output_count: 1,
        kind: Some(RecipeKind::Cook),
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "honey_candy",
        inputs: &[("honey", 2)],
        output: "honey_candy",
        output_count: 1,
        kind: Some(RecipeKind::Cook),
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "rope",
        inputs: &[("string", 2)],
        output: "rope",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "stone_statue",
        inputs: &[("stone", 5)],
        output: "stone_statue",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "flower_wreath",
        inputs: &[("flower", 3), ("fiber", 1)],
        output: "flower_wreath",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "embroidered_cloth",
        inputs: &[("cloth", 2), ("flower", 1)],
        output: "embroidered_cloth",
        output_count: 1,
        kind: Some(RecipeKind::Weave),
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "gem_ring",
        inputs: &[("gold_ingot", 1), ("ruby", 1)],
        output: "gem_ring",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "pearl_necklace",
        inputs: &[("pearl", 3), ("string", 1)],
        output: "pearl_necklace",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "workbench",
        inputs: &[("wood", 4)],
        output: "workbench",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "smithing_table",
        inputs: &[("iron_ingot", 2), ("wood", 2)],
        output: "smithing_table",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "furnace",
        inputs: &[("stone", 5)],
        output: "furnace",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "anvil",
        inputs: &[("iron_ingot", 3)],
        output: "anvil",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "storage_chest",
        inputs: &[("wood", 5)],
        output: "storage_chest",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "bed",
        inputs: &[("cloth", 2), ("wood", 3)],
        output: "bed",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "torch",
        inputs: &[("stick", 1), ("coal", 1)],
        output: "torch",
        output_count: 2,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "campfire",
        inputs: &[("wood", 3), ("coal", 1)],
        output: "campfire",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "well",
        inputs: &[("stone", 4), ("wood", 2)],
        output: "well",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "loom",
        inputs: &[("wood", 3), ("string", 2)],
        output: "loom",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "cooking_pot",
        inputs: &[("iron_ingot", 1), ("stone", 2)],
        output: "cooking_pot",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "auto_harvester",
        inputs: &[("iron_ingot", 3), ("wood", 4)],
        output: "auto_harvester",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "flower_pot",
        inputs: &[("clay", 2)],
        output: "flower_pot",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "mossy_stone_block",
        inputs: &[("stone", 2), ("fiber", 1)],
        output: "mossy_stone_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "sand_brick_block",
        inputs: &[("sand_block", 4)],
        output: "sand_brick_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "mud_brick_block",
        inputs: &[("mud_block", 4)],
        output: "mud_brick_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "snow_brick_block",
        inputs: &[("snow_block", 4)],
        output: "snow_brick_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "red_block",
        inputs: &[("wool_block", 1), ("flower", 1)],
        output: "red_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "blue_block",
        inputs: &[("wool_block", 1), ("sapphire", 1)],
        output: "blue_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "green_block",
        inputs: &[("wool_block", 1), ("emerald", 1)],
        output: "green_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "white_block",
        inputs: &[("wool_block", 1), ("salt", 1)],
        output: "white_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "black_block",
        inputs: &[("wool_block", 1), ("coal", 1)],
        output: "black_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "gunpowder",
        inputs: &[("sulfur", 1), ("coal", 1)],
        output: "gunpowder",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "ceramic",
        inputs: &[("clay", 2)],
        output: "ceramic",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "stir_fry",
        inputs: &[("cabbage", 1), ("pepper", 1), ("onion", 1)],
        output: "stir_fry",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "pickles",
        inputs: &[("cucumber", 1), ("salt", 1)],
        output: "pickles",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "fruit_punch",
        inputs: &[("apple", 1), ("grape", 1), ("berry", 1)],
        output: "fruit_punch",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "veggie_soup",
        inputs: &[("radish", 1), ("spinach", 1), ("onion", 1)],
        output: "veggie_soup",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "honey_tea",
        inputs: &[("honey", 1), ("herb", 1)],
        output: "honey_tea",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "cheese",
        inputs: &[("milk", 2)],
        output: "cheese",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "ceramic_vase",
        inputs: &[("ceramic", 3)],
        output: "ceramic_vase",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "silk_cloth",
        inputs: &[("silk", 2)],
        output: "silk_cloth",
        output_count: 1,
        kind: Some(RecipeKind::Weave),
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "painting",
        inputs: &[("paper", 2), ("flower", 1)],
        output: "painting",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "music_box",
        inputs: &[("wood", 3), ("iron_ingot", 1)],
        output: "music_box",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "stone_fence",
        inputs: &[("stone", 3)],
        output: "stone_fence",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "iron_fence",
        inputs: &[("iron_ingot", 2)],
        output: "iron_fence",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "wooden_gate",
        inputs: &[("wood", 3), ("stick", 2)],
        output: "wooden_gate",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "rug",
        inputs: &[("cloth", 2), ("string", 1)],
        output: "rug",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "cooked_meat",
        inputs: &[("raw_meat", 1)],
        output: "cooked_meat",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "grilled_chicken",
        inputs: &[("chicken_meat", 1)],
        output: "grilled_chicken",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "sashimi",
        inputs: &[("fish", 2)],
        output: "sashimi",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "egg_rice",
        inputs: &[("rice", 1), ("egg", 1)],
        output: "egg_rice",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "honey_toast",
        inputs: &[("bread", 1), ("honey", 1)],
        output: "honey_toast",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "apple_pie",
        inputs: &[("apple", 1), ("wheat", 1)],
        output: "apple_pie",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "grape_juice",
        inputs: &[("grape", 2)],
        output: "grape_juice",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "peach_juice",
        inputs: &[("peach", 2)],
        output: "peach_juice",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "curry",
        inputs: &[("rice", 1), ("potato", 1), ("carrot", 1), ("chili", 1)],
        output: "curry",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "miso_soup",
        inputs: &[("soybean", 2)],
        output: "miso_soup",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "tofu",
        inputs: &[("soybean", 3)],
        output: "tofu",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "fruit_salad",
        inputs: &[("apple", 1), ("grape", 1), ("strawberry", 1)],
        output: "fruit_salad",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "roasted_sweet_potato",
        inputs: &[("sweet_potato", 1)],
        output: "roasted_sweet_potato",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "pepper_stirfry",
        inputs: &[("onion", 1), ("pepper", 1)],
        output: "pepper_stirfry",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "eggplant_miso",
        inputs: &[("eggplant", 1), ("soybean", 1)],
        output: "eggplant_miso",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "cotton_candy",
        inputs: &[("sugar", 2)],
        output: "cotton_candy",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "caramel",
        inputs: &[("sugar", 1), ("honey", 1)],
        output: "caramel",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "jam",
        inputs: &[("strawberry", 1), ("sugar", 1)],
        output: "jam",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "dried_fruit",
        inputs: &[("grape", 1), ("apple", 1)],
        output: "dried_fruit",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "tomato_soup",
        inputs: &[("tomato", 2)],
        output: "tomato_soup",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "melon_bread",
        inputs: &[("wheat", 1), ("sugar", 1), ("melon", 1)],
        output: "melon_bread",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "deluxe_meal",
        inputs: &[("meal", 1), ("cooked_meat", 1)],
        output: "deluxe_meal",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "fishing_rod",
        inputs: &[("stick", 2), ("string", 1)],
        output: "fishing_rod",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "bow",
        inputs: &[("stick", 2), ("string", 1)],
        output: "bow",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "arrow",
        inputs: &[("stick", 1), ("flint", 1), ("feather", 1)],
        output: "arrow",
        output_count: 4,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "bucket",
        inputs: &[("iron_ingot", 2)],
        output: "bucket",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "compass",
        inputs: &[("iron_ingot", 1), ("glass", 1)],
        output: "compass",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "map_item",
        inputs: &[("paper", 3)],
        output: "map_item",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "gold_key",
        inputs: &[("gold_ingot", 1)],
        output: "gold_key",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "bomb",
        inputs: &[("charcoal", 2), ("flint", 1)],
        output: "bomb",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "dragon_charm",
        inputs: &[("dragon_scale", 1), ("string", 1)],
        output: "dragon_charm",
        output_count: 1,
        kind: None,
        rare_item: Some("dragon_egg"),
        rare_chance: Some(0.03),
    },
    Recipe {
        id: "ghost_lantern",
        inputs: &[("ghost_tear", 1), ("paper", 1)],
        output: "ghost_lantern",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "spider_silk",
        inputs: &[("spider_eye", 1), ("string", 2)],
        output: "spider_silk",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "turtle_shield",
        inputs: &[("turtle_scute", 2), ("leather", 1)],
        output: "turtle_shield",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "chest_box",
        inputs: &[("wood", 4)],
        output: "chest_box",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "market_stall",
        inputs: &[("wood", 4), ("cloth", 1)],
        output: "market_stall",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "flag_red",
        inputs: &[("cloth", 1), ("stick", 1)],
        output: "flag_red",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "flag_blue",
        inputs: &[("cloth", 1), ("stick", 1)],
        output: "flag_blue",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "fountain",
        inputs: &[("stone", 6), ("glass", 1)],
        output: "fountain",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "stairs",
        inputs: &[("planks_block", 2)],
        output: "stairs",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "bridge_block",
        inputs: &[("planks_block", 1), ("rope", 1)],
        output: "bridge_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "wood_gate_block",
        inputs: &[("planks_block", 2), ("stick", 1)],
        output: "wood_gate_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "stone_wall_block",
        inputs: &[("stone_brick_block", 2)],
        output: "stone_wall_block",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "scepter",
        inputs: &[("gold_ingot", 2), ("diamond", 1)],
        output: "scepter",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "tiara",
        inputs: &[("gold_ingot", 1), ("emerald", 1)],
        output: "tiara",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "star_crown",
        inputs: &[("crown", 1), ("star_shard", 1)],
        output: "star_crown",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "world_seed",
        inputs: &[("star_shard", 1), ("melon", 1), ("grape", 1)],
        output: "world_seed",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "ago_emblem",
        inputs: &[("mithril", 1), ("gold_ingot", 1)],
        output: "ago_emblem",
        output_count: 1,
        kind: None,
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "iron_ingot",
        inputs: &[("iron_ore", 2), ("coal", 1)],
        output: "iron_ingot",
        output_count: 1,
        kind: Some(RecipeKind::Smelt),
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "gold_ingot",
        inputs: &[("gold_ore", 2), ("coal", 1)],
        output: "gold_ingot",
        output_count: 1,
        kind: Some(RecipeKind::Smelt),
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "copper_ingot",
        inputs: &[("copper_ore", 2), ("coal", 1)],
        output: "copper_ingot",
        output_count: 1,
        kind: Some(RecipeKind::Smelt),
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "charcoal",
        inputs: &[("wood", 2)],
        output: "charcoal",
        output_count: 1,
        kind: Some(RecipeKind::Smelt),
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "string",
        inputs: &[("fiber", 2)],
        output: "string",
        output_count: 1,
        kind: Some(RecipeKind::Weave),
        rare_item: None,
        rare_chance: None,
    },
    Recipe {
        id: "cloth",
        inputs: &[("fiber", 3)],
        output: "cloth",
        output_count: 1,
        kind: Some(RecipeKind::Weave),
        rare_item: None,
        rare_chance: None,
    },
];

pub fn recipe_by_id(id: &str) -> Option<&'static Recipe> {
    RECIPES.iter().find(|r| r.id == id)
}

// ---------------------------------------------------------------- steal
/// steal の成功率。
pub const STEAL_SUCCESS_RATE: f64 = 0.4;
/// 奪える額 = 対象の所持金 × この割合（上限つき）。
pub const STEAL_BALANCE_RATE: f64 = 0.05;
/// 奪える額の絶対上限。
pub const STEAL_MAX_AMOUNT: i64 = 50;
/// 対象の所持金がこれ未満なら保護されて盗めない。
pub const STEAL_TARGET_MIN_COINS: i64 = 50;
/// 失敗時に相手へ払う罰金。
pub const STEAL_FINE_AMOUNT: i64 = 20;
/// steal 実行者のクールダウン（秒）。
pub const STEAL_ACTOR_COOLDOWN_SECONDS: i64 = 600;
/// steal された人の保護期間（秒）。
pub const STEAL_TARGET_COOLDOWN_SECONDS: i64 = 3600;
/// 怪盗マスク所持時の成功率ボーナス。
pub const THIEF_MASK_BONUS: f64 = 0.15;

// ---------------------------------------------------------------- 労働
/// 労働1回の空腹度コストと報酬。
pub const WORK_HUNGER_COST: i64 = 10;
pub const WORK_REWARD_COINS: i64 = 20;

// ---------------------------------------------------------------- 作物
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CropDef {
    pub id: &'static str,
    /// 植える種アイテム。
    pub seed_id: &'static str,
    /// 収穫で得られるアイテム。
    pub produce_id: &'static str,
    /// 植えてから収穫できるまでの分数。
    pub growth_minutes: i64,
    /// 適季（この季節は速く育つ。反対の季節は遅い）。
    pub season: Option<&'static str>,
    /// 1株からの収穫数。
    pub produce_count: i64,
}

pub static CROPS: &[CropDef] = &[
    CropDef {
        id: "wheat",
        seed_id: "wheat_seed",
        produce_id: "wheat",
        growth_minutes: 10,
        season: Some("spring"),
        produce_count: 2,
    },
    CropDef {
        id: "carrot",
        seed_id: "carrot_seed",
        produce_id: "carrot",
        growth_minutes: 12,
        season: Some("autumn"),
        produce_count: 2,
    },
    CropDef {
        id: "potato",
        seed_id: "potato_seed",
        produce_id: "potato",
        growth_minutes: 15,
        season: Some("autumn"),
        produce_count: 2,
    },
    CropDef {
        id: "cabbage",
        seed_id: "cabbage_seed",
        produce_id: "cabbage",
        growth_minutes: 16,
        season: Some("winter"),
        produce_count: 2,
    },
    CropDef {
        id: "strawberry",
        seed_id: "strawberry_seed",
        produce_id: "strawberry",
        growth_minutes: 14,
        season: Some("spring"),
        produce_count: 3,
    },
    CropDef {
        id: "tomato",
        seed_id: "tomato_seed",
        produce_id: "tomato",
        growth_minutes: 20,
        season: Some("summer"),
        produce_count: 2,
    },
    CropDef {
        id: "corn",
        seed_id: "corn_seed",
        produce_id: "corn",
        growth_minutes: 18,
        season: Some("summer"),
        produce_count: 2,
    },
    CropDef {
        id: "rice",
        seed_id: "rice_seed",
        produce_id: "rice",
        growth_minutes: 22,
        season: Some("summer"),
        produce_count: 2,
    },
    CropDef {
        id: "pumpkin",
        seed_id: "pumpkin_seed",
        produce_id: "pumpkin",
        growth_minutes: 30,
        season: Some("autumn"),
        produce_count: 1,
    },
    CropDef {
        id: "melon",
        seed_id: "melon_seed",
        produce_id: "melon",
        growth_minutes: 30,
        season: Some("summer"),
        produce_count: 1,
    },
    CropDef {
        id: "onion",
        seed_id: "onion_seed",
        produce_id: "onion",
        growth_minutes: 14,
        season: Some("spring"),
        produce_count: 2,
    },
    CropDef {
        id: "soybean",
        seed_id: "soybean_seed",
        produce_id: "soybean",
        growth_minutes: 16,
        season: Some("summer"),
        produce_count: 3,
    },
    CropDef {
        id: "cucumber",
        seed_id: "cucumber_seed",
        produce_id: "cucumber",
        growth_minutes: 15,
        season: Some("summer"),
        produce_count: 2,
    },
    CropDef {
        id: "eggplant",
        seed_id: "eggplant_seed",
        produce_id: "eggplant",
        growth_minutes: 20,
        season: Some("summer"),
        produce_count: 2,
    },
    CropDef {
        id: "sweet_potato",
        seed_id: "sweet_potato_seed",
        produce_id: "sweet_potato",
        growth_minutes: 18,
        season: Some("autumn"),
        produce_count: 2,
    },
    CropDef {
        id: "pepper",
        seed_id: "pepper_seed",
        produce_id: "pepper",
        growth_minutes: 18,
        season: Some("summer"),
        produce_count: 3,
    },
    CropDef {
        id: "grape",
        seed_id: "grape_seed",
        produce_id: "grape",
        growth_minutes: 26,
        season: Some("autumn"),
        produce_count: 2,
    },
    CropDef {
        id: "turnip",
        seed_id: "turnip_seed",
        produce_id: "turnip",
        growth_minutes: 12,
        season: Some("autumn"),
        produce_count: 2,
    },
    CropDef {
        id: "chili",
        seed_id: "chili_seed",
        produce_id: "chili",
        growth_minutes: 18,
        season: Some("summer"),
        produce_count: 3,
    },
    CropDef {
        id: "lettuce",
        seed_id: "lettuce_seed",
        produce_id: "lettuce",
        growth_minutes: 12,
        season: Some("spring"),
        produce_count: 2,
    },
    CropDef {
        id: "radish",
        seed_id: "radish_seed",
        produce_id: "radish",
        growth_minutes: 16,
        season: Some("winter"),
        produce_count: 2,
    },
    CropDef {
        id: "spinach",
        seed_id: "spinach_seed",
        produce_id: "spinach",
        growth_minutes: 13,
        season: Some("winter"),
        produce_count: 2,
    },
    CropDef {
        id: "daikon",
        seed_id: "daikon_seed",
        produce_id: "daikon",
        growth_minutes: 18,
        season: Some("winter"),
        produce_count: 2,
    },
    CropDef {
        id: "apple",
        seed_id: "apple_seed",
        produce_id: "apple",
        growth_minutes: 28,
        season: Some("autumn"),
        produce_count: 2,
    },
    CropDef {
        id: "peach",
        seed_id: "peach_seed",
        produce_id: "peach",
        growth_minutes: 30,
        season: Some("summer"),
        produce_count: 2,
    },
    CropDef {
        id: "cotton",
        seed_id: "cotton_seed",
        produce_id: "cotton",
        growth_minutes: 24,
        season: Some("autumn"),
        produce_count: 3,
    },
];

pub fn crop_by_id(id: &str) -> Option<&'static CropDef> {
    CROPS.iter().find(|c| c.id == id)
}

pub fn crop_by_seed_id(seed_id: &str) -> Option<&'static CropDef> {
    CROPS.iter().find(|c| c.seed_id == seed_id)
}

/// その種類の道具アイテム（素材段位の昇順）。
pub fn items_with_tool(kind: ToolKind) -> Vec<&'static ItemDef> {
    let mut out: Vec<&'static ItemDef> = ITEMS.iter().filter(|i| i.tool == Some(kind)).collect();
    out.sort_by_key(|i| i.tier.unwrap_or(0));
    out
}

/// 床ブロックのアイテム ID（tiles.ts の FLOOR_ITEM_IDS）。
pub static FLOOR_ITEM_IDS: &[&str] = &[
    "path_block",
    "ice_block",
    "honey_block",
    "slime_block",
    "bridge_block",
    "rail",
];

/// 柵のアイテム ID（tiles.ts の FENCE_ITEM_IDS）。
pub static FENCE_ITEM_IDS: &[&str] = &["fence_wood", "stone_fence", "iron_fence"];

/// 座席アイテムの ID（tiles.ts の SEAT_ITEM_IDS）。
#[allow(dead_code)]
pub static SEAT_ITEM_IDS: &[&str] = &["bench", "chair", "sofa"];

/// 床ブロック（固体にせず、上に乗れる）。
pub fn is_floor_item(item_id: &str) -> bool {
    FLOOR_ITEM_IDS.contains(&item_id)
}

/// 柵（家具扱いだが固体にする例外）。
pub fn is_fence_item(item_id: &str) -> bool {
    FENCE_ITEM_IDS.contains(&item_id)
}

/// 開閉できる門。
pub fn is_gate_item(item_id: &str) -> bool {
    item_id == "wooden_gate"
}

/// 座席アイテム（ワールド設置分）。
#[allow(dead_code)]
pub fn is_seat_item(item_id: &str) -> bool {
    SEAT_ITEM_IDS.contains(&item_id)
}

/// 収納コンテナの容量（containers.ts の CONTAINER_DEFS）。0 は非コンテナ。
pub fn container_capacity(item_id: &str) -> i64 {
    match item_id {
        "crate" => 8,
        "barrel" => 10,
        "chest_box" => 15,
        "storage_chest" => 20,
        _ => 0,
    }
}

/// 収納コンテナか（containers.ts の isContainerItem）。
pub fn is_container_item(item_id: &str) -> bool {
    container_capacity(item_id) > 0
}

/// 自動収穫機か（machines.ts の isMachineItem）。
pub fn is_machine_item(item_id: &str) -> bool {
    item_id == "auto_harvester"
}

/// 屋台か（stalls.ts の isStallItem）。
pub fn is_stall_item(item_id: &str) -> bool {
    item_id == "market_stall"
}

/// 看板か（tiles.ts の SIGN_ITEM_IDS）。
pub fn is_sign_item(item_id: &str) -> bool {
    item_id == "sign_board"
}

/// 展示棚か。
pub fn is_shelf_item(item_id: &str) -> bool {
    item_id == "item_shelf"
}

/// 井戸か。
pub fn is_well_item(item_id: &str) -> bool {
    item_id == "well"
}

/// 花を植えられる鉢か。
pub fn is_flower_pot_item(item_id: &str) -> bool {
    matches!(item_id, "planter" | "flower_pot")
}

/// 看板テキストの最大長（tiles.ts の SIGN_TEXT_MAX）。
pub const SIGN_TEXT_MAX: usize = 40;

/// 看板テキストの整形（制御文字→空白・trim・40文字切り）。
pub fn sanitize_sign_text(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    cleaned.trim().chars().take(SIGN_TEXT_MAX).collect()
}

/// 設置物 → 近くでできる作業種別（tiles.ts の PLACED_STATION_KINDS）。
/// 作業台=合成、鍛冶台=合成+強化、金床=強化、かまど=精錬、
/// 焚き火・調理鍋=調理、織り機=織り。
pub fn placed_station_kinds(item_id: &str) -> &'static [&'static str] {
    match item_id {
        "workbench" => &["craft"],
        "smithing_table" => &["craft", "enhance"],
        "anvil" => &["enhance"],
        "furnace" => &["smelt"],
        "campfire" | "cooking_pot" => &["cook"],
        "loom" => &["weave"],
        _ => &[],
    }
}

/// 設置物が移動の当たり判定を持つか（tiles.ts の placedBlockSolid）。
pub fn placed_block_solid(item_id: &str) -> bool {
    if is_floor_item(item_id) {
        return false;
    }
    if is_fence_item(item_id) {
        return true;
    }
    match item_by_id(item_id) {
        Some(def) => def.facility != Some(true),
        None => false,
    }
}

/// 床の歩行速度倍率（小道は速く、はちみつは遅い）。
pub fn floor_speed_multiplier(item_id: Option<&str>) -> f64 {
    match item_id {
        Some("path_block") => 1.3,
        Some("honey_block") => 0.5,
        _ => 1.0,
    }
}

/// ブロックの最大 HP の既定値。
pub const DEFAULT_BLOCK_HP: f64 = 10.0;

/// 要塞化で上乗せできる最大 HP の上限。
pub const FORTIFY_MAX_BONUS: f64 = 100.0;

/// そのブロックの要塞化ボーナス（上限で丸める）。
pub fn fort_bonus(fort: Option<f64>) -> f64 {
    match fort {
        Some(f) if f.is_finite() && f > 0.0 => f.floor().min(FORTIFY_MAX_BONUS),
        _ => 0.0,
    }
}

/// 設置ブロックの最大 HP（要塞化の上乗せ込み）。
pub fn block_max_hp_for(item_id: &str, fort: Option<f64>) -> f64 {
    let base = item_by_id(item_id)
        .and_then(|d| d.durability)
        .map(|d| d as f64)
        .unwrap_or(DEFAULT_BLOCK_HP);
    base + fort_bonus(fort)
}

/// 設置ブロックの残り HP 割合（1 = 無傷）。hp 未設定の旧データは満タン。
/// 定義の無いアイテムも満タン扱い（tiles.ts の blockHpFraction）。
pub fn block_hp_fraction(item_id: &str, hp: Option<f64>, fort: Option<f64>) -> f64 {
    if item_by_id(item_id).is_none() {
        return 1.0;
    }
    let Some(hp) = hp else {
        return 1.0;
    };
    let max = block_max_hp_for(item_id, fort);
    if max <= 0.0 {
        return 1.0;
    }
    (hp / max).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_counts_match_original() {
        // 原本 items.ts の件数（機械抽出時の実測）。
        assert_eq!(ITEMS.len(), 332);
        assert_eq!(RECIPES.len(), 171);
        assert_eq!(CROPS.len(), 26);
        assert_eq!(ITEM_ICON_IDS.len(), 312);
    }

    #[test]
    fn lookup_and_prices() {
        let potion = item_by_id("potion").unwrap();
        assert_eq!(potion.price, 760);
        assert_eq!(potion.hunger, Some(60));
        assert_eq!(potion.cure_poison, Some(true));
        assert_eq!(sell_price(potion), 456);
        assert!(item_by_id("nope").is_none());
        let axe = item_by_id("iron_axe").unwrap();
        assert_eq!(axe.tool, Some(ToolKind::Axe));
        assert_eq!(axe.tier, Some(3));
        // アイコンは ITEM_ICON_IDS にあるものだけ付く。
        assert_eq!(
            item_by_id("wooden_axe").unwrap().icon().as_deref(),
            Some("/img/worldbox/items/wooden_axe.png")
        );
        assert!(item_by_id("wheat").unwrap().icon().is_some());
    }

    #[test]
    fn recipes_and_crops() {
        let r = recipe_by_id("potion").unwrap();
        assert_eq!(r.rare_item, Some("star_shard"));
        assert_eq!(r.kind(), RecipeKind::Craft);
        let course = recipe_by_id("special_course").unwrap();
        assert_eq!(course.kind(), RecipeKind::Cook);
        let wheat = crop_by_seed_id("wheat_seed").unwrap();
        assert_eq!(wheat.id, "wheat");
        assert_eq!(wheat.produce_count, 2);
        let axes = items_with_tool(ToolKind::Axe);
        assert!(axes.len() >= 3);
        assert_eq!(axes[0].tier, Some(1));
    }

    #[test]
    fn solid_rules_match_oracle() {
        // 原本 TS を Node で実行した placedBlockSolid の値。
        let cases = [
            ("torch", false),
            ("lamp", false),
            ("rug", false),
            ("bed", false),
            ("stone_block", true),
            ("rail", false),
            ("wooden_gate", false),
            ("wooden_axe", true),
            ("workbench", false),
            ("fence_wood", true),
            ("stone_fence", true),
            ("path_block", false),
            ("tent", false),
            ("chest_box", false),
            ("unknown_xyz", false),
        ];
        for (id, want) in cases {
            assert_eq!(placed_block_solid(id), want, "{id}");
        }
    }

    #[test]
    fn item_lookup() {
        assert_eq!(
            item_by_id("ancient_relic").map(|d| d.name),
            Some("古代の遺物")
        );
        assert!(item_by_id("nope").is_none());
        assert_eq!(ITEMS.len(), 332);
    }
}
