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
//! TODO: render.py の庭画像（PIL 描画）は shared/image に相当機能が
//! 無いため未移植。Embed のテキスト行（Python 版 _pot_line と同内容）で
//! 代替する。画像化する場合は render_garden_png 相当を別途用意すること。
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
    ButtonStyle, CreateActionRow, CreateButton, CreateEmbed, CreateInteractionResponse,
    CreateInteractionResponseMessage, Message,
};

use super::econ::{disable_components, now_secs, wait_owner_action};
use crate::features::game::lobby::respond_ephemeral;
use crate::features::{Context, Data, Error};
use crate::logic::general::garden::{
    format_duration, new_plant, plant_status, settle_plant, Plant, Species, Stage, BONSAI_TRAITS,
    POT_COUNT,
};
use crate::logic::support::common::Json;
use crate::shared::json_store::{DirtyFlush, JsonStore};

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

/// 庭パネルの Embed（Python 版 GardenView.embed のテキスト版。
/// 画像は render.py 未移植のため付けない: TODO 参照）。
pub fn garden_embed(user: &GardenUser, now: i64) -> CreateEmbed {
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
    CreateEmbed::new()
        .title("🌱 grass simulator")
        .description(lines.join("\n"))
        .color(GARDEN_COLOR)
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
    let _ = message
        .channel_id
        .edit_message(
            http,
            message.id,
            serenity::EditMessage::new()
                .embed(garden_embed(&user, now))
                .components(garden_components(&user, selected, armed_remove, now)),
        )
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
    let message = interaction
        .channel_id
        .send_message(
            http,
            serenity::CreateMessage::new()
                .embed(garden_embed(&user, now))
                .components(garden_components(&user, 0, false, now)),
        )
        .await?;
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
    fn pot_line_for_empty_and_planted() {
        assert_eq!(pot_line(0, None, 1_800_000_000), "**鉢1**: 空き");
        let mut rng = StdRng::seed_from_u64(3);
        let plant = new_plant(Species::Tree, 1_800_000_000, &mut rng);
        let line = pot_line(1, Some(&plant), 1_800_000_000);
        assert!(line.starts_with("**鉢2**: 木（種）"), "{line}");
    }
}
