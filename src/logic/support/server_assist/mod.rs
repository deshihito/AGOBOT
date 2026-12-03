//! サーバーアシスト（ProBot 互換のサーバー補助機能群）の純粋ロジック。
//! 元: core/support/server_assist/__init__.py ＋ features/ 配下
//!
//! このバッチ（前半）で移植した範囲:
//! - `polls`: 投票の設定正規化・選択肢パース・票の集計と投票の適用
//! - `welcome`: 参加/退出メッセージの設定正規化・カードテーマ・文面部品
//!   （画像カードの描画そのものは対象外）
//! - `autorole`: 自動ロールの設定正規化・付与可能ロールの解決
//! - `autoreact`: 自動リアクションの設定正規化・絵文字パース・既読管理
//! - `autothread`: 自動スレッドの設定正規化・スレッド名生成・既読管理
//! - `stickyroles`: ロール復元の設定正規化・保存/復元の計画
//! - `leveling`: レベル報酬の設定正規化・報酬解決・入力パース
//! - この mod.rs 自体: 共有部品（`as_int` / `format_template` /
//!   `has_manage_permission` / `can_assign_roles`）
//!
//! 後半バッチで移植した範囲:
//! - `invites`: 招待トラッカーの設定正規化・使用済み招待の特定
//! - `serverlog`: サーバーログの設定正規化・記録対象の判定
//! - `stats`: サーバー統計の設定正規化・集計・チャンネル改名の間隔判定
//! - `suggestions`: 提案の設定正規化・投票の適用・埋め込み文面
//! - `starboard`: スターボードの設定正規化・リアクション集計・埋め込み文面
//! - `reactionroles`: リアクションロールの設定正規化・対応表パース
//! - `warnings`: 警告の設定正規化・処分の段階判定・警告履歴の記録
//! - `applications`: 応募の設定正規化・状態ラベル・埋め込み文面
//! - `webhookbuilder`: Webhook 投稿の設定正規化・ユーザー名サニタイズ
//! - `tempvoice`: 一時VCの設定正規化・チャンネル名生成・改名クレーム管理
//! - `automod`: 自動モデレーションの設定正規化・違反検出・スパム追跡
//! - `customreplies`: 自動返信の設定正規化・トリガー照合・応答選択
//! - `embedbuilder`: 埋め込みビルダーのテンプレート正規化・色パース・構築
//! - `events`: イベントの設定正規化・開始時刻パース・出欠集計・埋め込み文面
//! - `shiritori_resident`: 常駐しりとりの状態正規化・チェーン適用
//! - `timed`: タイマー告知の時刻パース・スケジュール/リマインダー正規化・送信判定
//! - `luna_ai`: 常駐AIの設定正規化・人格検証・応答可否判定・文脈整形・
//!   RAG検索・出力サニタイズ・応答分割（LLM実行は対象外）
//!
//! 対象外: Discord 配線（View/Modal/イベントハンドラ）、設定の DB 実保存
//! （guild_settings ストア）、KVStore への実保存、画像描画。
//! 各 feature の `settings` は保存済みの生 dict（JSON）を受けて Python 版と
//! 同じ正規化を行う。保存とイベント配送は配線側の責務。
//!
//! Python 版との差分:
//! - JSON の値は同梱の最小限の `Json` 型で受ける（依存追加を避けるため）。
//!   整数リテラルは `Json::Int`、小数は `Json::Num` になり、Python の
//!   int / float の isinstance 判定を再現できる。
//! - `format_template` の member / guild は属性を型に切り出した
//!   `TemplateMember` / `TemplateGuild` で受ける。
//! - ロールの序列比較は discord.py と同じく position のみで判定する
//!   （`RoleInfo`）。実ロールの取得は配線側の責務。
//! - 文字列の切り捨ては Python のスライスに合わせ文字数単位。
//!   `str.strip()` は Rust の `trim()` で近似（どちらも Unicode 空白）。

pub mod applications;
pub mod automod;
pub mod autoreact;
pub mod autorole;
pub mod autothread;
pub mod customreplies;
pub mod embedbuilder;
pub mod events;
pub mod invites;
pub mod leveling;
pub mod luna_ai;
pub mod polls;
pub mod reactionroles;
pub mod serverlog;
pub mod shiritori_resident;
pub mod starboard;
pub mod stats;
pub mod stickyroles;
pub mod suggestions;
pub mod tempvoice;
pub mod timed;
pub mod warnings;
pub mod webhookbuilder;
pub mod welcome;

use std::collections::{HashSet, VecDeque};

// ---------------------------------------------------------------------
// 最小限の JSON 値（Python の dict/list/int/float 判定の再現用）
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// Python の `isinstance(v, int) and not isinstance(v, bool)` 相当
    /// （`__init__.py` の `as_int` と同じ判定）。
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Json::Int(n) => Some(*n),
            _ => None,
        }
    }

    /// Python の `isinstance(v, int)` そのまま（bool も int として通る）。
    /// `int(True) == 1` の変換まで含む。
    pub fn as_int_loose(&self) -> Option<i64> {
        match self {
            Json::Int(n) => Some(*n),
            Json::Bool(b) => Some(*b as i64),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    /// Python の `bool(v)`（真理値判定）。
    pub fn truthy(&self) -> bool {
        match self {
            Json::Null => false,
            Json::Bool(b) => *b,
            Json::Int(n) => *n != 0,
            Json::Num(n) => *n != 0.0,
            Json::Str(s) => !s.is_empty(),
            Json::Arr(items) => !items.is_empty(),
            Json::Obj(pairs) => !pairs.is_empty(),
        }
    }
}

/// 設定値の真理値（キーが無い場合は False）。Python の
/// `bool(raw.get(key, False))` 相当。
pub fn setting_bool(raw: &Json, key: &str) -> bool {
    raw.get(key).map(|v| v.truthy()).unwrap_or(false)
}

/// Python の `str(v)`（スカラー値のみ）。
/// コンテナは Python では repr 表記になるが、通常の設定値には現れないため
/// JSON 風の最小表記に倒す（既知の差分）。
pub fn py_str(value: &Json) -> String {
    match value {
        Json::Null => "None".to_string(),
        Json::Bool(b) => {
            if *b {
                "True".to_string()
            } else {
                "False".to_string()
            }
        }
        Json::Int(n) => n.to_string(),
        Json::Num(n) => py_float_str(*n),
        Json::Str(s) => s.clone(),
        Json::Arr(items) => {
            let parts: Vec<String> = items.iter().map(py_str).collect();
            format!("[{}]", parts.join(", "))
        }
        Json::Obj(pairs) => {
            let parts: Vec<String> = pairs
                .iter()
                .map(|(k, v)| format!("{}: {}", k, py_str(v)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
    }
}

/// Python の `str(float)` の近似（1.0 → "1.0"、12.9 → "12.9"）。
/// 指数表記になる範囲（1e16 以上・1e-4 未満）では表記が異なり得る。
pub fn py_float_str(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 {
            "inf".to_string()
        } else {
            "-inf".to_string()
        };
    }
    if value == value.trunc() && value.abs() < 1e16 {
        format!("{:.1}", value)
    } else {
        format!("{}", value)
    }
}

/// Python の `round(x)`（銀行丸め＝偶数への丸め）。
pub fn py_round(value: f64) -> i64 {
    value.round_ties_even() as i64
}

/// Python の文字列スライス `s[:max]`（文字数単位）。
pub fn truncate_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

// ---------------------------------------------------------------------
// __init__.py の共有部品
// ---------------------------------------------------------------------

/// 設定セクション名（`section(key)`）。
pub fn section(key: &str) -> String {
    format!("assist_{}", key)
}

/// `has_manage_permission`: 管理者またはサーバー管理権限を持つか。
pub fn has_manage_permission(administrator: bool, manage_guild: bool) -> bool {
    administrator || manage_guild
}

/// ロールの最小表現（discord.py の Role のうち判定に使う属性だけ）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoleInfo {
    pub id: i64,
    /// 序列（大きいほど上位）。discord.py のロール比較は position のみ。
    pub position: i32,
    pub is_default: bool,
    pub managed: bool,
}

/// `can_assign_roles` を行う人の権限と最上位ロール。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActorRoles {
    pub administrator: bool,
    pub manage_roles: bool,
    /// 操作者の最上位ロールの position（取得できない場合は None）。
    pub top_role_position: Option<i32>,
}

/// `can_assign_roles`: 操作者が対象ロールを実際に管理できるか。
/// `guild_roles` は (ロールID, position) の一覧。ギルド自体が無い場合は
/// None を渡す（Python 版はロールが引けないため全て読み飛ばす）。
pub fn can_assign_roles(
    actor: &ActorRoles,
    guild_roles: Option<&[(i64, i32)]>,
    role_ids: &[i64],
) -> bool {
    if actor.administrator {
        return true;
    }
    if !actor.manage_roles {
        return false;
    }
    let top = match actor.top_role_position {
        Some(top) => top,
        None => return true,
    };
    for role_id in role_ids {
        let position = guild_roles
            .and_then(|roles| roles.iter().find(|(id, _)| id == role_id))
            .map(|(_, position)| *position);
        if let Some(position) = position {
            if position >= top {
                return false;
            }
        }
    }
    true
}

// ---------------------------------------------------------------------
// format_template（__init__.py）
// ---------------------------------------------------------------------

/// `format_template` が member から読む属性。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TemplateMember {
    pub id: Option<i64>,
    pub mention: Option<String>,
    pub display_name: Option<String>,
    pub name: Option<String>,
}

/// `format_template` が guild から読む属性。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TemplateGuild {
    pub name: Option<String>,
    pub member_count: Option<i64>,
}

/// `format_template`: 文書化されたプレースホルダだけを literal に置換する。
/// 置換順は Python 版の dict 順（{user} → {name} → {id} → {server} →
/// {count}）で、結果は 2000 文字に切り捨てる。空または空白だけの
/// テンプレートは空文字列になる。
pub fn format_template(template: &str, member: &TemplateMember, guild: &TemplateGuild) -> String {
    let mut text = if template.trim().is_empty() {
        String::new()
    } else {
        template.to_string()
    };
    let user = match &member.mention {
        Some(mention) if !mention.is_empty() => mention.clone(),
        _ => format!("<@{}>", member.id.unwrap_or(0)),
    };
    let name = match &member.display_name {
        Some(display) if !display.is_empty() => display.clone(),
        _ => member
            .name
            .clone()
            .unwrap_or_else(|| "メンバー".to_string()),
    };
    let id = member.id.map(|v| v.to_string()).unwrap_or_default();
    let server = guild.name.clone().unwrap_or_else(|| "サーバー".to_string());
    let count = match guild.member_count {
        Some(count) if count != 0 => count.to_string(),
        _ => String::new(),
    };
    for (placeholder, value) in [
        ("{user}", user),
        ("{name}", name),
        ("{id}", id),
        ("{server}", server),
        ("{count}", count),
    ] {
        text = text.replace(placeholder, &value);
    }
    truncate_chars(&text, 2000)
}

// ---------------------------------------------------------------------
// 既読セット（autoreact / autothread の `_remember`）
// ---------------------------------------------------------------------

/// OrderedDict ベースの既読管理。上限を超えたら古い順に追い出す。
/// 既にある ID を再度覚えようとしても順序は変わらない（Python 版どおり）。
#[derive(Debug, Clone)]
pub struct SeenSet {
    order: VecDeque<i64>,
    members: HashSet<i64>,
    limit: usize,
}

impl SeenSet {
    pub fn new(limit: usize) -> Self {
        SeenSet {
            order: VecDeque::new(),
            members: HashSet::new(),
            limit,
        }
    }

    /// 初めて見る ID なら覚えて true、既知なら false。
    pub fn remember(&mut self, message_id: i64) -> bool {
        if self.members.contains(&message_id) {
            return false;
        }
        self.members.insert(message_id);
        self.order.push_back(message_id);
        while self.order.len() > self.limit {
            if let Some(oldest) = self.order.pop_front() {
                self.members.remove(&oldest);
            }
        }
        true
    }

    pub fn reset(&mut self) {
        self.order.clear();
        self.members.clear();
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }
}

// ---------------------------------------------------------------------
// クールダウン（polls の _last_create / _last_vote / _last_refresh）
// ---------------------------------------------------------------------

/// `now - last < cooldown` の間はブロックする単純なクールダウン表。
/// 未記録のキーは last = 0.0 として判定する（Python 版どおり）。
#[derive(Debug, Clone, Default)]
pub struct CooldownMap<K: Eq + std::hash::Hash + Copy> {
    last: std::collections::HashMap<K, f64>,
}

impl<K: Eq + std::hash::Hash + Copy> CooldownMap<K> {
    pub fn new() -> Self {
        CooldownMap {
            last: std::collections::HashMap::new(),
        }
    }

    /// クールダウンを通過できたら時刻を記録して true。
    pub fn try_acquire(&mut self, key: K, now: f64, cooldown: f64) -> bool {
        let last = self.last.get(&key).copied().unwrap_or(0.0);
        if now - last < cooldown {
            return false;
        }
        self.last.insert(key, now);
        true
    }

    pub fn reset(&mut self) {
        self.last.clear();
    }
}

#[cfg(test)]
pub(crate) fn obj(pairs: Vec<(&str, Json)>) -> Json {
    Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_int_matches_oracle() {
        // Python: [5, True, False, 5.0, "5", None, -3, 0]
        let values = [
            Json::Int(5),
            Json::Bool(true),
            Json::Bool(false),
            Json::Num(5.0),
            Json::Str("5".into()),
            Json::Null,
            Json::Int(-3),
            Json::Int(0),
        ];
        let got: Vec<Option<i64>> = values.iter().map(|v| v.as_int()).collect();
        assert_eq!(
            got,
            vec![Some(5), None, None, None, None, None, Some(-3), Some(0)]
        );
        // loose 版は bool を通す
        assert_eq!(Json::Bool(true).as_int_loose(), Some(1));
        assert_eq!(Json::Bool(false).as_int_loose(), Some(0));
        assert_eq!(Json::Num(5.0).as_int_loose(), None);
    }

    #[test]
    fn section_prefix() {
        assert_eq!(section("polls"), "assist_polls");
    }

    #[test]
    fn manage_permission() {
        assert!(has_manage_permission(true, false));
        assert!(has_manage_permission(false, true));
        assert!(!has_manage_permission(false, false));
    }

    #[test]
    fn can_assign_roles_matches_oracle() {
        let roles = [(100, 5), (200, 10), (300, 15)];
        let admin = ActorRoles {
            administrator: true,
            manage_roles: false,
            top_role_position: Some(10),
        };
        let no_manage = ActorRoles {
            administrator: false,
            manage_roles: false,
            top_role_position: Some(10),
        };
        let manager = ActorRoles {
            administrator: false,
            manage_roles: true,
            top_role_position: Some(10),
        };
        let manager_no_top = ActorRoles {
            top_role_position: None,
            ..manager
        };
        // Python オラクル: [True, False, True, False, False, True, True, True]
        assert!(can_assign_roles(&admin, Some(&roles), &[300]));
        assert!(!can_assign_roles(&no_manage, Some(&roles), &[100]));
        assert!(can_assign_roles(&manager, Some(&roles), &[100]));
        assert!(!can_assign_roles(&manager, Some(&roles), &[200])); // 同位置は >= で不可
        assert!(!can_assign_roles(&manager, Some(&roles), &[300]));
        assert!(can_assign_roles(&manager, Some(&roles), &[999])); // 存在しないロールは読み飛ばす
        assert!(can_assign_roles(&manager_no_top, Some(&roles), &[300]));
        assert!(can_assign_roles(&manager, None, &[100])); // ギルドなし
    }

    #[test]
    fn format_template_matches_oracle() {
        let member = TemplateMember {
            id: Some(42),
            mention: Some("<@42>".into()),
            display_name: Some("表示名".into()),
            name: Some("名前".into()),
        };
        let guild = TemplateGuild {
            name: Some("鯖".into()),
            member_count: Some(123),
        };
        assert_eq!(
            format_template("{user} {name} {server} {count} {id}", &member, &guild),
            "<@42> 表示名 鯖 123 42"
        );
        assert_eq!(format_template("", &member, &guild), "");
        assert_eq!(format_template("   ", &member, &guild), "");
        assert_eq!(
            format_template("{unknown} {user}", &member, &guild),
            "{unknown} <@42>"
        );
        let seven = TemplateMember {
            id: Some(7),
            mention: None,
            display_name: None,
            name: Some("七".into()),
        };
        assert_eq!(format_template("{user}", &seven, &guild), "<@7>");
        assert_eq!(format_template("{name}", &seven, &guild), "七");
        let empty_display = TemplateMember {
            display_name: Some(String::new()),
            ..seven.clone()
        };
        assert_eq!(format_template("{name}", &empty_display, &guild), "七");
        let zero = TemplateGuild {
            member_count: Some(0),
            ..guild.clone()
        };
        assert_eq!(format_template("{count}", &member, &zero), "");
        let none_count = TemplateGuild {
            member_count: None,
            ..guild.clone()
        };
        assert_eq!(format_template("{count}", &member, &none_count), "");
        let long = "x".repeat(2500);
        assert_eq!(
            format_template(&long, &member, &guild).chars().count(),
            2000
        );
        // id 属性が無い member
        let no_id = TemplateMember {
            id: None,
            mention: Some(String::new()),
            display_name: Some("d".into()),
            name: Some("n".into()),
        };
        assert_eq!(format_template("{user}", &no_id, &guild), "<@0>");
        assert_eq!(format_template("{id}", &no_id, &guild), "");
    }

    #[test]
    fn py_round_is_bankers() {
        assert_eq!(py_round(2.5), 2);
        assert_eq!(py_round(3.5), 4);
        assert_eq!(py_round(0.5), 0);
        assert_eq!(py_round(1.5), 2);
        assert_eq!(py_round(-2.5), -2);
        assert_eq!(py_round(2.4), 2);
        assert_eq!(py_round(2.6), 3);
    }

    #[test]
    fn py_str_scalars() {
        assert_eq!(py_str(&Json::Int(123)), "123");
        assert_eq!(py_str(&Json::Bool(true)), "True");
        assert_eq!(py_str(&Json::Bool(false)), "False");
        assert_eq!(py_str(&Json::Null), "None");
        assert_eq!(py_str(&Json::Num(1.0)), "1.0");
        assert_eq!(py_str(&Json::Num(12.9)), "12.9");
        assert_eq!(py_str(&Json::Str("a".into())), "a");
    }

    #[test]
    fn seen_set_remember_and_evict() {
        let mut seen = SeenSet::new(1000);
        assert!(seen.remember(1));
        assert!(seen.remember(2));
        assert!(!seen.remember(1));
        assert!(seen.remember(3));
        seen.reset();
        assert!(seen.remember(1));

        let mut big = SeenSet::new(1000);
        for i in 0..=1000 {
            big.remember(i);
        }
        assert_eq!(big.len(), 1000);
        assert!(big.remember(0)); // 追い出されているので再登録できる
        assert!(!big.remember(1000)); // まだ残っている
    }

    #[test]
    fn cooldown_map_blocks_within_window() {
        let mut map: CooldownMap<(i64, i64)> = CooldownMap::new();
        assert!(map.try_acquire((1, 2), 100.0, 60.0));
        assert!(!map.try_acquire((1, 2), 150.0, 60.0));
        assert!(map.try_acquire((1, 2), 160.0, 60.0));
        assert!(map.try_acquire((1, 3), 100.0, 60.0));
        // 未記録キーは last=0.0 扱い（Python 版どおり now < cooldown だと弾く）
        let mut fresh: CooldownMap<i64> = CooldownMap::new();
        assert!(!fresh.try_acquire(7, 30.0, 60.0));
        assert!(fresh.try_acquire(7, 60.0, 60.0));
    }
}
