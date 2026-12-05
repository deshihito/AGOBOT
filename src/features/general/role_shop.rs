//! 有期限ロールショップの Discord 配線（商品設定＋購入＋期限管理）。
//! 元: src/core/general/role_shop/cog.py（RoleShopCog / RoleShopView /
//!     RegisterRoleView / RegisterModal / DeleteProductView /
//!     RoleShopManageView）
//!     src/core/general/role_shop/role_shop.py（RoleShopStore）
//!
//! 呼び出し形態は Python 版に合わせる:
//! - 商品（ロール・価格・期間）はギルド単位で guild_settings の
//!   raw セクション "role_shop"（{"items": {role_id: {"price", "days"}}}`）
//!   に置く。読み書きは logic 側の純粋ヘルパー
//!   （products / with_product / without_product）経由。
//! - 購入で付与したロールの期限は data/role_shop.json
//!   （環境変数 ROLE_SHOP_DATA_PATH で変更可）に Python 版と同じ形式
//!   {"grants": {gid: {uid: {role_id: ISO 8601 文字列}}}} で持つ。
//! - 支払いは Data の LocalWallet 経由（理由コードは logic 側
//!   HISTORY_REASON = "role_buy"。取引履歴への記録は DB 依存のため
//!   TODO: 未記録、lottery と同じ）。
//! - 入口は /general の general:role_shop（dispatch 値 "role_shop"、購入）と
//!   general:role_shop_manage（dispatch 値 "role_shop_manage"、商品管理）。
//!
//! カタログ画像（role_shop_panel_png）は render_panel_png で生成し、
//! 商品があるときは Embed を画像参照のみにする（Python 版どおり）。
//! 商品が無いとき・フォントが読めないときはテキスト Embed のみ。
//! 定期スイープ（10分ごと＋起動時）は spawn_sweep で張り、
//! main.rs の setup から起動する。
//!
//! Python 版との差分:
//! - 保存のフラッシュは DirtyFlush（20件/60秒）でなく変更のたびに行う。
//! - Bot のロール管理権限・序列チェックはキャッシュにギルドが無い場合
//!   HTTP 取得で代替し、取得できない場合は序列チェックを省略する
//!   （Python 版は guild.me 前提）。

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, CreateActionRow, CreateAttachment, CreateButton, CreateEmbed, CreateInputText,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateModal, CreateSelectMenu,
    CreateSelectMenuKind, CreateSelectMenuOption, GuildId, InputTextStyle, Message, Permissions,
    RoleId, UserId,
};

use super::econ::{
    civil_from_days, disable_components, epoch_from_iso, followup_text, iso_from_epoch,
    jst_day_number, now_secs, wait_owner_action,
};
use crate::features::game::board::load_board_font;
use crate::features::game::lobby::{prompt_modal, respond_ephemeral, start_ephemeral};
use crate::features::game::prison_block;
use crate::features::{Context, Data, Error};
use crate::logic::general::role_shop::{
    extended_grant_until, find_product, grant_expired, products, with_product, without_product,
    Product, ProductEntry, SectionItems, HISTORY_REASON, SECTION,
};
use crate::logic::general::wallet::{fmt_thousands, ChangeOutcome};
use crate::logic::support::common::Json;
use crate::logic::support::messages::circulation_action_failed;
use crate::shared::economy_image::{render_panel_png, PanelRow, PanelSection};
use crate::shared::image::fmt_int;
use crate::shared::json_store::{DirtyFlush, JsonStore};

/// パネルの色（Python 版 SHOP_COLOR）。
pub const SHOP_COLOR: u32 = 0x9B59B6;
/// パネルのタイムアウト（Python 版 RoleShopView の timeout=300）。
const PANEL_TIMEOUT: Duration = Duration::from_secs(300);
/// 管理系サブビューのタイムアウト（Python 版 180 秒）。
const MANAGE_TIMEOUT: Duration = Duration::from_secs(180);

// ---------------------------------------------------------------------------
// 期限ストア（Python 版 RoleShopStore）
// ---------------------------------------------------------------------------

/// role_shop.json の保存先（Python 版 ROLE_SHOP_DATA_PATH 優先）。
pub fn role_shop_path() -> PathBuf {
    match std::env::var_os("ROLE_SHOP_DATA_PATH") {
        Some(path) => PathBuf::from(path),
        None => crate::features::game::data_file("role_shop.json"),
    }
}

/// 付与期限の配線側ストア。grants は
/// ギルドID文字列 → ユーザーID文字列 → ロールID文字列 → 期限（Unix 秒）。
/// 保存時は Python 版と同じ ISO 8601 文字列に変換する。
pub struct RoleShopFeature {
    file: JsonStore,
    grants: BTreeMap<String, BTreeMap<String, BTreeMap<String, i64>>>,
}

impl RoleShopFeature {
    /// 既定の保存先で開く。
    pub fn load_default() -> Self {
        Self::load_from(role_shop_path())
    }

    /// 保存先を指定して開く。
    pub fn load_from(path: PathBuf) -> Self {
        let file = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        let mut grants: BTreeMap<String, BTreeMap<String, BTreeMap<String, i64>>> = BTreeMap::new();
        if let Some(Json::Obj(guilds)) = file.state().get("grants") {
            for (gid, users) in guilds {
                let Json::Obj(user_pairs) = users else {
                    continue;
                };
                let mut cleaned_users = BTreeMap::new();
                for (uid, roles) in user_pairs {
                    let Json::Obj(role_pairs) = roles else {
                        continue;
                    };
                    let cleaned_roles: BTreeMap<String, i64> = role_pairs
                        .iter()
                        .filter_map(|(rid, until)| match until {
                            Json::Str(text) => {
                                epoch_from_iso(text).map(|epoch| (rid.clone(), epoch as i64))
                            }
                            Json::Int(n) => Some((rid.clone(), *n)),
                            Json::Num(n) => Some((rid.clone(), *n as i64)),
                            _ => None,
                        })
                        .collect();
                    if !cleaned_roles.is_empty() {
                        cleaned_users.insert(uid.clone(), cleaned_roles);
                    }
                }
                if !cleaned_users.is_empty() {
                    grants.insert(gid.clone(), cleaned_users);
                }
            }
        }
        Self { file, grants }
    }

    /// 状態を Python 版と同じ JSON 形式で保存する。
    fn sync(&mut self) {
        let guild_pairs: Vec<(String, Json)> = self
            .grants
            .iter()
            .map(|(gid, users)| {
                let user_pairs: Vec<(String, Json)> = users
                    .iter()
                    .map(|(uid, roles)| {
                        let role_pairs: Vec<(String, Json)> = roles
                            .iter()
                            .map(|(rid, until)| {
                                (rid.clone(), Json::Str(iso_from_epoch(*until as f64)))
                            })
                            .collect();
                        (uid.clone(), Json::Obj(role_pairs))
                    })
                    .collect();
                (gid.clone(), Json::Obj(user_pairs))
            })
            .collect();
        let root = Json::Obj(vec![("grants".to_string(), Json::Obj(guild_pairs))]);
        self.file.update(|slot| *slot = root);
        self.file.flush();
    }

    /// 有効な期限（期限切れは lazy に消して None。Python 版 _active_until_locked）。
    pub fn active_until(
        &mut self,
        guild_id: u64,
        user_id: u64,
        role_id: u64,
        now: i64,
    ) -> Option<i64> {
        let until = self
            .grants
            .get(&guild_id.to_string())
            .and_then(|users| users.get(&user_id.to_string()))
            .and_then(|roles| roles.get(&role_id.to_string()))
            .copied()?;
        if grant_expired(until, now) {
            self.remove(guild_id, user_id, role_id);
            return None;
        }
        Some(until)
    }

    /// 付与（再購入は現在の期限から延長）し、新しい期限を返す（Python 版 grant）。
    pub fn grant(&mut self, guild_id: u64, user_id: u64, role_id: u64, days: i64, now: i64) -> i64 {
        let current = self.active_until(guild_id, user_id, role_id, now);
        let until = extended_grant_until(current, now, days);
        self.grants
            .entry(guild_id.to_string())
            .or_default()
            .entry(user_id.to_string())
            .or_default()
            .insert(role_id.to_string(), until);
        self.sync();
        until
    }

    /// 付与記録を消す（Python 版 remove）。消せたら true。
    pub fn remove(&mut self, guild_id: u64, user_id: u64, role_id: u64) -> bool {
        let gid = guild_id.to_string();
        let uid = user_id.to_string();
        let rid = role_id.to_string();
        let mut changed = false;
        if let Some(users) = self.grants.get_mut(&gid) {
            if let Some(roles) = users.get_mut(&uid) {
                changed = roles.remove(&rid).is_some();
                if roles.is_empty() {
                    users.remove(&uid);
                }
            }
            if users.is_empty() {
                self.grants.remove(&gid);
            }
        }
        if changed {
            self.sync();
        }
        changed
    }

    /// 期限切れの (guild_id, user_id, role_id)（記録は消さない。Python 版 expired）。
    pub fn expired(&self, now: i64) -> Vec<(u64, u64, u64)> {
        let mut result = Vec::new();
        for (gid, users) in &self.grants {
            for (uid, roles) in users {
                for (rid, until) in roles {
                    if grant_expired(*until, now) {
                        if let (Ok(g), Ok(u), Ok(r)) =
                            (gid.parse::<u64>(), uid.parse::<u64>(), rid.parse::<u64>())
                        {
                            result.push((g, u, r));
                        }
                    }
                }
            }
        }
        result
    }

    /// そのユーザーの有効な付与 {role_id: until}（期限切れは lazy に消す。
    /// Python 版 grants_of_user）。
    pub fn grants_of_user(&mut self, guild_id: u64, user_id: u64, now: i64) -> BTreeMap<u64, i64> {
        let role_ids: Vec<u64> = self
            .grants
            .get(&guild_id.to_string())
            .and_then(|users| users.get(&user_id.to_string()))
            .map(|roles| {
                roles
                    .keys()
                    .filter_map(|rid| rid.parse::<u64>().ok())
                    .collect()
            })
            .unwrap_or_default();
        let mut result = BTreeMap::new();
        for role_id in role_ids {
            if let Some(until) = self.active_until(guild_id, user_id, role_id, now) {
                result.insert(role_id, until);
            }
        }
        result
    }
}

// ---------------------------------------------------------------------------
// 商品（guild_settings の raw セクション）
// ---------------------------------------------------------------------------

fn json_i64(value: Option<&Json>) -> Option<i64> {
    match value {
        Some(Json::Int(n)) => Some(*n),
        Some(Json::Num(n)) => Some(*n as i64),
        _ => None,
    }
}

/// セクションから商品 items を読む（Python 版 _section 相当）。
pub fn section_items(data: &Data, guild_id: u64) -> SectionItems {
    let section = data
        .guild_settings
        .get_raw_section(guild_id as i64, SECTION);
    let mut items = SectionItems::new();
    if let Some(Json::Obj(entries)) = section.get("items") {
        for (role_id, entry) in entries {
            items.insert(
                role_id.clone(),
                ProductEntry {
                    price: json_i64(entry.get("price")),
                    days: json_i64(entry.get("days")),
                },
            );
        }
    }
    items
}

/// 商品 items をセクションへ保存する（Python 版 _save_items 相当）。
pub fn save_items(data: &Data, guild_id: u64, items: &SectionItems) {
    let pairs: Vec<(String, Json)> = items
        .iter()
        .map(|(role_id, entry)| {
            let mut fields = Vec::new();
            if let Some(price) = entry.price {
                fields.push(("price".to_string(), Json::Int(price)));
            }
            if let Some(days) = entry.days {
                fields.push(("days".to_string(), Json::Int(days)));
            }
            (role_id.clone(), Json::Obj(fields))
        })
        .collect();
    data.guild_settings.update_raw_section(
        guild_id as i64,
        SECTION,
        &[("items".to_string(), Some(Json::Obj(pairs)))],
        data.monotonic_now(),
    );
}

/// 商品を登録/更新する（Python 版 register_product の保存部分。
/// 権限・Bot 序列の確認は呼び出し側）。結果文を返す。
pub fn register_product(data: &Data, guild_id: u64, role_id: u64, price: i64, days: i64) -> String {
    let items = section_items(data, guild_id);
    match with_product(&items, role_id, price, days) {
        Ok(next) => {
            save_items(data, guild_id, &next);
            format!(
                "🛒 **<@&{role_id}>** を登録しました（{} AGO／{days}日）。",
                fmt_thousands(price)
            )
        }
        Err(error) => circulation_action_failed(&error.0),
    }
}

/// 商品の登録を削除する（Python 版 unregister_product の保存部分）。
pub fn unregister_product(data: &Data, guild_id: u64, role_id: u64) -> String {
    let items = section_items(data, guild_id);
    if find_product(&items, role_id).is_none() {
        return circulation_action_failed("その商品は登録されていません。");
    }
    save_items(data, guild_id, &without_product(&items, role_id));
    format!("🗑️ **<@&{role_id}>** の登録を削除しました（購入済みの期限はそのまま残ります）。")
}

// ---------------------------------------------------------------------------
// 表示（Python 版 snapshot / shop_embed）
// ---------------------------------------------------------------------------

/// 期限の表示（Python 版 strftime("%m/%d %H:%M")、JST）。
pub fn format_until_jst(until: i64) -> String {
    let (_, month, day) = civil_from_days(jst_day_number(until as f64));
    let jst_secs = (until + 9 * 3600).rem_euclid(86_400);
    format!(
        "{month:02}/{day:02} {:02}:{:02}",
        jst_secs / 3600,
        (jst_secs % 3600) / 60
    )
}

/// 表示用スナップショット（Python 版 RoleShopCog.snapshot）。
pub struct ShopSnapshot {
    pub products: Vec<(Product, String)>,
    pub grants: BTreeMap<u64, i64>,
    pub can_manage: bool,
}

/// ギルドのロール表（role_id → ロール名・position）。取得失敗時は空。
async fn guild_roles(http: &serenity::Context, guild_id: u64) -> HashMap<RoleId, serenity::Role> {
    if let Some(guild) = http.cache.guild(GuildId::new(guild_id)) {
        return guild.roles.clone();
    }
    GuildId::new(guild_id)
        .roles(&http.http)
        .await
        .unwrap_or_default()
}

/// スナップショットを組み立てる。can_manage は呼び出し側の
/// interaction.member の権限で判定して渡す。
pub async fn build_snapshot(
    http: &serenity::Context,
    data: &Data,
    guild_id: u64,
    user_id: u64,
    can_manage: bool,
) -> ShopSnapshot {
    let roles = guild_roles(http, guild_id).await;
    let items = section_items(data, guild_id);
    let products = products(&items)
        .into_iter()
        .map(|product| {
            let name = roles
                .get(&RoleId::new(product.role_id))
                .map(|role| role.name.clone())
                .unwrap_or_else(|| "（削除済みのロール）".to_string());
            (product, name)
        })
        .collect();
    let grants = {
        let mut shop = data.role_shop.lock().unwrap();
        shop.grants_of_user(guild_id, user_id, now_secs())
    };
    ShopSnapshot {
        products,
        grants,
        can_manage,
    }
}

/// ショップ画像のファイル名（cog.py SHOP_FILENAME）。
pub const SHOP_FILENAME: &str = "role_shop.png";
/// ショップ画像のアクセント（cog.py SHOP_ACCENT）。
pub const SHOP_ACCENT: (u8, u8, u8) = (155, 89, 182);

/// カタログ画像の行（Python 版 role_shop_rows）。
pub fn shop_rows(snapshot: &ShopSnapshot) -> Vec<PanelRow> {
    snapshot
        .products
        .iter()
        .map(|(product, name)| {
            let mut row = PanelRow::new(
                name.clone(),
                format!("{} AGO／{}日", fmt_int(product.price), product.days),
            );
            if let Some(until) = snapshot.grants.get(&product.role_id) {
                row = row.with_sub(format!("所持中（{} まで）", format_until_jst(*until)));
            }
            row
        })
        .collect()
}

/// ロールショップの商品カタログ画像（Python 版 role_shop_panel_png）。
/// 商品が無いとき・フォントが読めないときは None。
pub fn shop_png(snapshot: &ShopSnapshot) -> Option<Vec<u8>> {
    if snapshot.products.is_empty() {
        return None;
    }
    let font = load_board_font()?;
    let sections = vec![PanelSection::new(None, shop_rows(snapshot))];
    Some(render_panel_png(
        &font,
        "ロールショップ",
        &sections,
        SHOP_ACCENT,
        "",
        "",
        None,
        &std::collections::HashMap::new(),
        "データがありません。",
        "role-shop",
    ))
}

/// ロールショップの Embed（Python 版 shop_embed）。
/// `with_image` のときは画像参照のみ（本文の二重表示を避ける）。
pub fn shop_embed(snapshot: &ShopSnapshot, with_image: bool) -> CreateEmbed {
    let mut embed = CreateEmbed::new()
        .title("ロールショップ")
        .colour(SHOP_COLOR);
    if snapshot.products.is_empty() {
        embed = embed.description("まだ商品が登録されていません。");
        return embed;
    }
    if with_image {
        return embed.image(format!("attachment://{SHOP_FILENAME}"));
    }
    for (product, name) in &snapshot.products {
        let mut value = format!("{} AGO／{}日", fmt_thousands(product.price), product.days);
        if let Some(until) = snapshot.grants.get(&product.role_id) {
            value += &format!("\n所持中（{} まで）", format_until_jst(*until));
        }
        embed = embed.field(name.clone(), value, false);
    }
    embed
}

/// 購入パネルのコンポーネント（Python 版 RoleShopView.refresh）。
pub fn shop_components(snapshot: &ShopSnapshot) -> Vec<CreateActionRow> {
    let mut rows: Vec<CreateActionRow> = Vec::new();
    let mut current: Vec<CreateButton> = Vec::new();
    for (product, name) in &snapshot.products {
        if current.len() == 5 {
            rows.push(CreateActionRow::Buttons(std::mem::take(&mut current)));
        }
        if rows.len() >= 4 {
            break;
        }
        let label: String = format!("買う: {name}").chars().take(80).collect();
        current.push(
            CreateButton::new(format!("role_shop:buy:{}", product.role_id))
                .label(label)
                .style(ButtonStyle::Success),
        );
    }
    if !current.is_empty() {
        rows.push(CreateActionRow::Buttons(current));
    }
    if snapshot.can_manage && rows.len() < 5 {
        rows.push(CreateActionRow::Buttons(vec![CreateButton::new(
            "role_shop:manage",
        )
        .label("商品管理")
        .style(ButtonStyle::Primary)]));
    }
    rows
}

/// 操作者（interaction の member）がロール管理権限を持つか
/// （Python 版 member.guild_permissions.manage_roles）。
pub fn member_can_manage(interaction: &serenity::ComponentInteraction) -> bool {
    interaction
        .member
        .as_ref()
        .and_then(|member| member.permissions)
        .map(|perms| perms.contains(Permissions::MANAGE_ROLES))
        .unwrap_or(false)
}

/// Bot がそのロールを付け外しできるか。不可なら理由（Python 版 _bot_can_manage）。
/// キャッシュ/HTTP でロール表が取れない場合は None（チェック省略）。
pub async fn bot_problem(
    http: &serenity::Context,
    bot_id: UserId,
    guild_id: u64,
    role_id: u64,
) -> Option<String> {
    let roles = guild_roles(http, guild_id).await;
    let role = roles.get(&RoleId::new(role_id))?;
    let bot_member = GuildId::new(guild_id).member(http, bot_id).await.ok()?;
    let bot_top = bot_member
        .roles
        .iter()
        .filter_map(|rid| roles.get(rid))
        .map(|role| i32::from(role.position))
        .max()
        .unwrap_or(0);
    if i32::from(role.position) >= bot_top {
        return Some("そのロールはBotの最上位ロール以上のため扱えません。".to_string());
    }
    None
}

// ---------------------------------------------------------------------------
// 購入（Python 版 RoleShopCog.buy）
// ---------------------------------------------------------------------------

/// ロールを購入する。結果文を返す（Python 版 buy）。
/// 取引履歴の記録は TODO（冒頭コメント参照、HISTORY_REASON は logic 側）。
pub async fn execute_buy(
    http: &serenity::Context,
    bot_id: UserId,
    data: &Data,
    guild_id: u64,
    user_id: u64,
    role_id: u64,
) -> String {
    if let Some(blocked) = prison_block(data, user_id) {
        return circulation_action_failed(&blocked);
    }
    let items = section_items(data, guild_id);
    let Some(product) = find_product(&items, role_id) else {
        return circulation_action_failed("その商品は販売されていません。");
    };
    let roles = guild_roles(http, guild_id).await;
    if !roles.contains_key(&RoleId::new(role_id)) {
        return circulation_action_failed("ロールが見つかりませんでした。");
    }
    if let Some(problem) = bot_problem(http, bot_id, guild_id, role_id).await {
        return circulation_action_failed(&format!("購入できません: {problem}"));
    }
    let price = product.price;
    let balance_or_error = match data.wallet.change_balance(user_id, -price, true) {
        ChangeOutcome::Updated(balance) => balance,
        ChangeOutcome::Insufficient => {
            return circulation_action_failed(&format!(
                "コインが足りません（{} AGO 必要です）。",
                fmt_thousands(price)
            ));
        }
        ChangeOutcome::Failed => {
            return circulation_action_failed(
                "コインの更新に失敗しました。時間をおいて再試行してください。",
            );
        }
    };
    let _ = balance_or_error;
    let member = match GuildId::new(guild_id)
        .member(http, UserId::new(user_id))
        .await
    {
        Ok(member) => member,
        Err(_) => {
            let _ = data.wallet.change_balance(user_id, price, false);
            return circulation_action_failed(
                "メンバー情報を取得できませんでした。コインは返金しました。",
            );
        }
    };
    if let Err(error) = member.add_role(http, RoleId::new(role_id)).await {
        tracing::error!(
            "role_shop: ロール付与に失敗 guild={guild_id} user={user_id} role={role_id}: {error}"
        );
        // debit 済みなので返金する（Python 版と同じ）。
        match data.wallet.change_balance_with(
            user_id,
            price,
            false,
            Some(crate::logic::general::wallet::NEW_USER_BALANCE),
        ) {
            ChangeOutcome::Updated(_) => {
                circulation_action_failed("ロールを付与できませんでした。コインは返金しました。")
            }
            _ => circulation_action_failed(
                "ロールを付与できず、コインの返金にも失敗しました。運営へ連絡してください。",
            ),
        }
    } else {
        let until = {
            let mut shop = data.role_shop.lock().unwrap();
            shop.grant(guild_id, user_id, role_id, product.days, now_secs())
        };
        let _ = HISTORY_REASON;
        format!(
            "🎉 **<@&{role_id}>** を購入しました（{} まで）。",
            format_until_jst(until)
        )
    }
}

// ---------------------------------------------------------------------------
// 期限切れ剥奪（Python 版 sweep_expired）
// ---------------------------------------------------------------------------

/// 期限切れの付与を剥奪し、処理した件数を返す（Python 版 sweep_expired）。
pub async fn sweep_expired(http: &serenity::Context, data: &Data) -> usize {
    sweep_expired_with(http, &data.role_shop).await
}

/// sweep_expired の本体（ストアを直接受ける形）。
pub async fn sweep_expired_with(
    http: &serenity::Context,
    store: &std::sync::Mutex<RoleShopFeature>,
) -> usize {
    let now = now_secs();
    let expired = {
        let shop = store.lock().unwrap();
        shop.expired(now)
    };
    let mut processed = 0;
    for (guild_id, user_id, role_id) in expired {
        let mut keep = false;
        if let Ok(member) = GuildId::new(guild_id)
            .member(http, UserId::new(user_id))
            .await
        {
            if member.roles.contains(&RoleId::new(role_id)) {
                if let Err(error) = member.remove_roles(http, &[RoleId::new(role_id)]).await {
                    tracing::error!(
                        "role_shop: 期限切れロールの剥奪に失敗 guild={guild_id} user={user_id} role={role_id}: {error}"
                    );
                    keep = true; // 次のスイープで再試行する。
                }
            }
        }
        if keep {
            continue;
        }
        let mut shop = store.lock().unwrap();
        shop.remove(guild_id, user_id, role_id);
        processed += 1;
    }
    processed
}

/// 起動時スイープ＋10分ごとの定期スイープを張る
/// （Python 版 cog_load の _startup_sweep と sweep_loop 相当）。
/// main.rs の setup から呼ぶ。
pub fn spawn_sweep(
    ctx: serenity::Context,
    store: std::sync::Arc<std::sync::Mutex<RoleShopFeature>>,
) {
    tokio::spawn(async move {
        sweep_expired_with(&ctx, &store).await;
        let mut timer = tokio::time::interval(Duration::from_secs(600));
        timer.tick().await;
        loop {
            timer.tick().await;
            sweep_expired_with(&ctx, &store).await;
        }
    });
}

/// 期限切れ一覧（チェック用。Python 版 RoleShopStore.expired の公開ラッパ）。
pub fn expired_grants(data: &Data, now: i64) -> Vec<(u64, u64, u64)> {
    let shop = data.role_shop.lock().unwrap();
    shop.expired(now)
}

// ---------------------------------------------------------------------------
// 購入パネル（Python 版 RoleShopView）
// ---------------------------------------------------------------------------

async fn refresh_shop_panel(
    http: &serenity::Context,
    ctx: &Context<'_>,
    data: &Data,
    message: &Message,
    owner: u64,
    guild_id: u64,
    can_manage: bool,
) {
    let snapshot = build_snapshot(http, data, guild_id, owner, can_manage).await;
    let _ = ctx;
    let png = shop_png(&snapshot);
    let mut edit = serenity::EditMessage::new()
        .embed(shop_embed(&snapshot, png.is_some()))
        .components(shop_components(&snapshot))
        .remove_all_attachments();
    if let Some(bytes) = png {
        edit = edit.new_attachment(CreateAttachment::bytes(bytes, SHOP_FILENAME.to_string()));
    }
    let _ = message
        .channel_id
        .edit_message(http, message.id, edit)
        .await;
}

/// 購入パネルを進行する（Python 版 RoleShopView）。
pub async fn drive_shop_panel(
    ctx: &Context<'_>,
    data: &Data,
    message: Message,
    owner: u64,
    guild_id: u64,
    can_manage: bool,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let bot_id = ctx.framework().bot_id;
    loop {
        let Some(interaction) =
            wait_owner_action(http, &shard, &message, owner, PANEL_TIMEOUT).await
        else {
            disable_components(http, &message).await;
            return Ok(());
        };
        let custom_id = interaction.data.custom_id.clone();
        if let Some(role_id) = custom_id
            .strip_prefix("role_shop:buy:")
            .and_then(|value| value.parse::<u64>().ok())
        {
            interaction
                .create_response(
                    http,
                    CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
                )
                .await?;
            let text = execute_buy(http, bot_id, data, guild_id, owner, role_id).await;
            followup_text(http, &interaction, &text).await?;
            refresh_shop_panel(http, ctx, data, &message, owner, guild_id, can_manage).await;
        } else if custom_id == "role_shop:manage" {
            open_manage_panel(ctx, data, &interaction, owner).await?;
            refresh_shop_panel(http, ctx, data, &message, owner, guild_id, can_manage).await;
        }
    }
}

/// /general パネル（dispatch 値 "role_shop"）から購入パネルを開く入口。
pub async fn open_panel(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let Some(guild_id) = interaction.guild_id.map(|g| g.get()) else {
        respond_ephemeral(
            http,
            interaction,
            "ロールショップはサーバー内でのみ使えます。",
        )
        .await?;
        return Ok(());
    };
    // 起動時スイープ相当: 開くたびに期限切れを lazy に剥奪する。
    let _ = sweep_expired(http, data).await;
    let can_manage = member_can_manage(interaction);
    let snapshot = build_snapshot(http, data, guild_id, owner, can_manage).await;
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Defer(CreateInteractionResponseMessage::new()),
        )
        .await?;
    let png = shop_png(&snapshot);
    let mut builder = serenity::CreateMessage::new()
        .embed(shop_embed(&snapshot, png.is_some()))
        .components(shop_components(&snapshot));
    if let Some(bytes) = png {
        builder = builder.add_file(CreateAttachment::bytes(bytes, SHOP_FILENAME.to_string()));
    }
    let message = interaction.channel_id.send_message(http, builder).await?;
    drive_shop_panel(ctx, data, message, owner, guild_id, can_manage).await
}

// ---------------------------------------------------------------------------
// 商品管理（Python 版 RoleShopManageView / RegisterRoleView /
// RegisterModal / DeleteProductView）
// ---------------------------------------------------------------------------

/// 管理パネルの Embed（Python 版 RoleShopManageView.embed）。
pub fn manage_embed(snapshot: &ShopSnapshot) -> CreateEmbed {
    CreateEmbed::new()
        .title("ロールショップ商品管理")
        .description(format!(
            "登録中の商品: **{} 件**\n商品の登録・削除は下のボタンから行えます。",
            snapshot.products.len()
        ))
        .colour(SHOP_COLOR)
}

pub fn manage_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("role_shop_manage:register")
            .label("商品を登録")
            .style(ButtonStyle::Primary),
        CreateButton::new("role_shop_manage:delete")
            .label("商品を削除")
            .style(ButtonStyle::Danger),
    ])]
}

/// 登録フロー: ロールセレクト（ephemeral）→ 価格・期間モーダル → 登録。
async fn run_register_flow(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
    owner: u64,
    guild_id: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let select = CreateSelectMenu::new(
        "role_shop_manage:role_select",
        CreateSelectMenuKind::Role {
            default_roles: None,
        },
    )
    .placeholder("登録するロールを選択")
    .min_values(1)
    .max_values(1);
    let message = start_ephemeral(
        http,
        interaction,
        "登録するロールを選んでください。",
        vec![CreateActionRow::SelectMenu(select)],
    )
    .await?;
    let Some(picked) = wait_owner_action(http, &shard, &message, owner, MANAGE_TIMEOUT).await
    else {
        return Ok(());
    };
    let role_id = match &picked.data.kind {
        serenity::ComponentInteractionDataKind::RoleSelect { values } => {
            values.first().map(|id| id.get())
        }
        _ => None,
    };
    let Some(role_id) = role_id else {
        respond_ephemeral(http, &picked, "ロールを取得できませんでした。").await?;
        return Ok(());
    };
    if let Some(problem) = bot_problem(http, ctx.framework().bot_id, guild_id, role_id).await {
        respond_ephemeral(http, &picked, &problem).await?;
        return Ok(());
    }
    let modal = CreateModal::new("role_shop_manage:register_modal", "ロールを商品として登録")
        .components(vec![
            CreateActionRow::InputText(
                CreateInputText::new(InputTextStyle::Short, "価格（AGO）", "price")
                    .placeholder("例: 3000")
                    .max_length(10)
                    .required(true),
            ),
            CreateActionRow::InputText(
                CreateInputText::new(InputTextStyle::Short, "期間（日数）", "days")
                    .placeholder("例: 30")
                    .max_length(4)
                    .required(true),
            ),
        ]);
    let Some(submit) = prompt_modal(
        http,
        &shard,
        &picked,
        modal,
        "role_shop_manage:register_modal",
        owner,
        MANAGE_TIMEOUT,
    )
    .await
    else {
        return Ok(());
    };
    let price_raw = crate::features::support::modal_value(&submit, "price");
    let days_raw = crate::features::support::modal_value(&submit, "days");
    let (Ok(price), Ok(days)) = (
        price_raw.trim().parse::<i64>(),
        days_raw.trim().parse::<i64>(),
    ) else {
        submit
            .create_response(
                http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content("価格と期間は数字で入力してください。")
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    };
    let text = register_product(data, guild_id, role_id, price, days);
    submit
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(text)
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

/// 削除フロー: 商品セレクト（ephemeral）→ 登録削除。
async fn run_delete_flow(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
    owner: u64,
    guild_id: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let snapshot = build_snapshot(http, data, guild_id, owner, true).await;
    if snapshot.products.is_empty() {
        respond_ephemeral(http, interaction, "登録されている商品がありません。").await?;
        return Ok(());
    }
    let options: Vec<CreateSelectMenuOption> = snapshot
        .products
        .iter()
        .map(|(product, name)| {
            let label: String = name.chars().take(100).collect();
            CreateSelectMenuOption::new(label, product.role_id.to_string())
        })
        .collect();
    let select = CreateSelectMenu::new(
        "role_shop_manage:delete_select",
        CreateSelectMenuKind::String { options },
    )
    .placeholder("削除する商品を選択");
    let message = start_ephemeral(
        http,
        interaction,
        "削除する商品を選んでください。",
        vec![CreateActionRow::SelectMenu(select)],
    )
    .await?;
    let Some(picked) = wait_owner_action(http, &shard, &message, owner, MANAGE_TIMEOUT).await
    else {
        return Ok(());
    };
    let role_id = match &picked.data.kind {
        serenity::ComponentInteractionDataKind::StringSelect { values } => {
            values.first().and_then(|value| value.parse::<u64>().ok())
        }
        _ => None,
    };
    let Some(role_id) = role_id else {
        respond_ephemeral(http, &picked, "商品を取得できませんでした。").await?;
        return Ok(());
    };
    let text = unregister_product(data, guild_id, role_id);
    respond_ephemeral(http, &picked, &text).await?;
    Ok(())
}

/// 管理パネルを進行する（Python 版 RoleShopManageView）。
pub async fn drive_manage_panel(
    ctx: &Context<'_>,
    data: &Data,
    message: Message,
    owner: u64,
    guild_id: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    loop {
        let Some(interaction) =
            wait_owner_action(http, &shard, &message, owner, MANAGE_TIMEOUT).await
        else {
            disable_components(http, &message).await;
            return Ok(());
        };
        match interaction.data.custom_id.as_str() {
            "role_shop_manage:register" => {
                run_register_flow(ctx, data, &interaction, owner, guild_id).await?;
            }
            "role_shop_manage:delete" => {
                run_delete_flow(ctx, data, &interaction, owner, guild_id).await?;
            }
            _ => {}
        }
        // 登録・削除の結果を管理パネルへ反映する。
        let snapshot = build_snapshot(http, data, guild_id, owner, true).await;
        let _ = message
            .channel_id
            .edit_message(
                http,
                message.id,
                serenity::EditMessage::new()
                    .embed(manage_embed(&snapshot))
                    .components(manage_components()),
            )
            .await;
    }
}

/// /general パネル（dispatch 値 "role_shop_manage"）から商品管理を開く入口。
/// 管理権限がある人だけに ephemeral で開く（Python 版 open_manage）。
pub async fn open_manage_panel(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &serenity::ComponentInteraction,
    owner: u64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let Some(guild_id) = interaction.guild_id.map(|g| g.get()) else {
        respond_ephemeral(
            http,
            interaction,
            "ロールショップはサーバー内でのみ使えます。",
        )
        .await?;
        return Ok(());
    };
    if !member_can_manage(interaction) {
        respond_ephemeral(
            http,
            interaction,
            "商品を管理するにはロール管理（Manage Roles）権限が必要です。",
        )
        .await?;
        return Ok(());
    }
    let snapshot = build_snapshot(http, data, guild_id, owner, true).await;
    let message = start_ephemeral(
        http,
        interaction,
        "ロールショップ商品管理",
        manage_components(),
    )
    .await?;
    // start_ephemeral は content 前提のため、Embed へ差し替える。
    let _ = message
        .channel_id
        .edit_message(
            http,
            message.id,
            serenity::EditMessage::new()
                .content("")
                .embed(manage_embed(&snapshot))
                .components(manage_components()),
        )
        .await;
    drive_manage_panel(ctx, data, message, owner, guild_id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_feature() -> (RoleShopFeature, PathBuf) {
        let path =
            std::env::temp_dir().join(format!("agobot-role-shop-test-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        (RoleShopFeature::load_from(path.clone()), path)
    }

    #[test]
    fn grant_extends_and_expires_lazily() {
        let (mut feature, path) = temp_feature();
        let now = 1_800_000_000;
        // 未付与: now + 30日。
        assert_eq!(feature.grant(1, 2, 3, 30, now), now + 30 * 86_400);
        // 再購入: 現在の期限から延長。
        assert_eq!(feature.grant(1, 2, 3, 30, now + 86_400), now + 60 * 86_400);
        assert_eq!(
            feature.active_until(1, 2, 3, now + 86_400),
            Some(now + 60 * 86_400)
        );
        // 期限切れは expired に載り、active_until で lazy に消える。
        assert_eq!(feature.expired(now + 61 * 86_400), vec![(1, 2, 3)]);
        assert_eq!(feature.active_until(1, 2, 3, now + 61 * 86_400), None);
        assert!(feature.expired(now + 61 * 86_400).is_empty());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn grants_roundtrip_keeps_iso_format() {
        let (mut feature, path) = temp_feature();
        let now = 1_800_000_000;
        feature.grant(10, 20, 30, 7, now);
        let raw = std::fs::read_to_string(&path).unwrap();
        // Python 版と同じ grants 形式＋ISO 文字列であること。
        assert!(raw.contains("\"grants\""), "{raw}");
        assert!(raw.contains("+09:00"), "{raw}");
        let reopened = RoleShopFeature::load_from(path.clone());
        assert_eq!(
            reopened
                .grants
                .get("10")
                .and_then(|u| u.get("20"))
                .and_then(|r| r.get("30")),
            Some(&(now + 7 * 86_400))
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn shop_png_renders_when_products_exist() {
        let mut grants = BTreeMap::new();
        grants.insert(100u64, 1_800_000_000i64);
        let snapshot = ShopSnapshot {
            products: vec![(
                Product {
                    role_id: 100,
                    price: 3000,
                    days: 30,
                },
                "VIP".to_string(),
            )],
            grants,
            can_manage: false,
        };
        // 行の組み立てはフォント無しでも検証できる。
        let rows = shop_rows(&snapshot);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].label, "VIP");
        assert_eq!(rows[0].value, "3,000 AGO／30日");
        assert_eq!(rows[0].sub, "所持中（01/15 17:00 まで）");
        if load_board_font().is_some() {
            let png = shop_png(&snapshot).expect("商品があるので PNG が出る");
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
            let img = image::load_from_memory(&png).unwrap();
            assert_eq!(img.width(), 1000);
        }
        // 商品が無ければ PNG なし（Python 版どおり）。
        let empty = ShopSnapshot {
            products: Vec::new(),
            grants: BTreeMap::new(),
            can_manage: false,
        };
        assert!(shop_png(&empty).is_none());
    }

    #[test]
    fn format_until_jst_matches_strftime() {
        // 1_800_000_000 = 2027-01-15T08:00:00Z = JST 17:00。
        assert_eq!(format_until_jst(1_800_000_000), "01/15 17:00");
    }

    #[test]
    fn section_items_parsing_skips_broken() {
        let mut items = SectionItems::new();
        items.insert(
            "100".to_string(),
            ProductEntry {
                price: Some(300),
                days: Some(7),
            },
        );
        items.insert(
            "bad".to_string(),
            ProductEntry {
                price: None,
                days: Some(1),
            },
        );
        let list = products(&items);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].role_id, 100);
    }
}
