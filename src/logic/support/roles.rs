//! ロールパネルの設定整形・付与可否判定・一括適用の集計の純粋ロジック。
//! 元: core/support/roles.py（設定の正規化と assignable_role_error は
//! core/support/common.py の get_role_panel_settings / assignable_role_error）
//!
//! 対象外: パネルの Discord 配線（View・Select）、実際のロール付与/解除の
//! 実行、メンバー一覧の取得。
//!
//! Python 版との差分:
//! - ロールの上下比較は discord.py の Role 比較（position、同順位なら id）
//!   を (position, id) の組で再現する。
//! - target_label は Python 版が dict 引きで KeyError になる未知モードを
//!   None で返す（一括適用側は normalize_target_mode で "humans" に倒す）。

// ---------------------------------------------------------------------
// 最小限の JSON 値とパーサ（FxTwitter 応答・設定の解釈用）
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

    pub fn as_arr(&self) -> Option<&Vec<Json>> {
        match self {
            Json::Arr(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    /// Python の真値判定（None/False/0/0.0/""/[]/{} は False）。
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

/// JSON テキストをパースする（失敗は None）。
pub fn parse_json(text: &str) -> Option<Json> {
    let mut parser = JsonParser {
        chars: text.chars().collect(),
        pos: 0,
    };
    parser.skip_ws();
    let value = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos != parser.chars.len() {
        return None;
    }
    Some(value)
}

struct JsonParser {
    chars: Vec<char>,
    pos: usize,
}

impl JsonParser {
    fn skip_ws(&mut self) {
        while self.pos < self.chars.len()
            && matches!(self.chars[self.pos], ' ' | '\t' | '\n' | '\r')
        {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Option<Json> {
        match self.peek()? {
            '{' => {
                self.pos += 1;
                let mut pairs = Vec::new();
                self.skip_ws();
                if self.peek() == Some('}') {
                    self.pos += 1;
                    return Some(Json::Obj(pairs));
                }
                loop {
                    self.skip_ws();
                    let key = match self.parse_value()? {
                        Json::Str(s) => s,
                        _ => return None,
                    };
                    self.skip_ws();
                    if self.peek() != Some(':') {
                        return None;
                    }
                    self.pos += 1;
                    self.skip_ws();
                    let value = self.parse_value()?;
                    pairs.push((key, value));
                    self.skip_ws();
                    match self.peek()? {
                        ',' => self.pos += 1,
                        '}' => {
                            self.pos += 1;
                            return Some(Json::Obj(pairs));
                        }
                        _ => return None,
                    }
                }
            }
            '[' => {
                self.pos += 1;
                let mut items = Vec::new();
                self.skip_ws();
                if self.peek() == Some(']') {
                    self.pos += 1;
                    return Some(Json::Arr(items));
                }
                loop {
                    self.skip_ws();
                    items.push(self.parse_value()?);
                    self.skip_ws();
                    match self.peek()? {
                        ',' => self.pos += 1,
                        ']' => {
                            self.pos += 1;
                            return Some(Json::Arr(items));
                        }
                        _ => return None,
                    }
                }
            }
            '"' => self.parse_string(),
            't' => self.parse_lit("true", Json::Bool(true)),
            'f' => self.parse_lit("false", Json::Bool(false)),
            'n' => self.parse_lit("null", Json::Null),
            _ => self.parse_number(),
        }
    }

    fn parse_lit(&mut self, lit: &str, value: Json) -> Option<Json> {
        for expected in lit.chars() {
            if self.peek() != Some(expected) {
                return None;
            }
            self.pos += 1;
        }
        Some(value)
    }

    fn parse_string(&mut self) -> Option<Json> {
        if self.peek() != Some('"') {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        loop {
            let c = self.peek()?;
            self.pos += 1;
            match c {
                '"' => return Some(Json::Str(out)),
                '\\' => {
                    let esc = self.peek()?;
                    self.pos += 1;
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'b' => out.push('\u{0008}'),
                        'f' => out.push('\u{000C}'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let hi = self.parse_hex4()?;
                            if (0xD800..0xDC00).contains(&hi) {
                                if self.peek() == Some('\\') {
                                    self.pos += 1;
                                    if self.peek() == Some('u') {
                                        self.pos += 1;
                                        let lo = self.parse_hex4()?;
                                        let c = 0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00);
                                        out.push(char::from_u32(c)?);
                                        continue;
                                    }
                                    return None;
                                }
                                return None;
                            }
                            out.push(char::from_u32(hi)?);
                        }
                        _ => return None,
                    }
                }
                _ => out.push(c),
            }
        }
    }

    fn parse_hex4(&mut self) -> Option<u32> {
        let mut value: u32 = 0;
        for _ in 0..4 {
            let c = self.peek()?;
            self.pos += 1;
            value = value * 16 + c.to_digit(16)?;
        }
        Some(value)
    }

    fn parse_number(&mut self) -> Option<Json> {
        let start = self.pos;
        if self.peek() == Some('-') {
            self.pos += 1;
        }
        let mut is_float = false;
        while let Some(c) = self.peek() {
            match c {
                '0'..='9' => self.pos += 1,
                '.' | 'e' | 'E' | '+' | '-' => {
                    is_float = true;
                    self.pos += 1;
                }
                _ => break,
            }
        }
        if self.pos == start {
            return None;
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        if !is_float {
            if let Ok(v) = text.parse::<i64>() {
                return Some(Json::Int(v));
            }
        }
        text.parse::<f64>().ok().map(Json::Num)
    }
}

/// core/support/common.py の _support_int（bool でない int のみ通す）。
fn support_int(value: Option<&Json>) -> Option<i64> {
    match value {
        Some(Json::Int(n)) => Some(*n),
        _ => None,
    }
}

// ---------------------------------------------------------------------
// 設定の整形
// ---------------------------------------------------------------------

pub const ROLE_PANEL_SECTION: &str = "role_panel";
pub const ROLE_PANEL_MAX_ROLES: usize = 25;

#[derive(Debug, Clone, PartialEq)]
pub struct RolePanelSettings {
    pub enabled: bool,
    pub panel_channel_id: Option<i64>,
    pub roles: Vec<i64>,
}

/// get_role_panel_settings: 保存済みセクション（Json）を整形済み設定にする。
pub fn get_role_panel_settings(raw: Option<&Json>) -> RolePanelSettings {
    let raw = raw.filter(|r| matches!(r, Json::Obj(_)));
    let get = |key: &str| raw.and_then(|r| r.get(key));
    let enabled = match get("enabled") {
        Some(Json::Bool(b)) => *b,
        _ => true,
    };
    let mut roles: Vec<i64> = Vec::new();
    if let Some(Json::Arr(values)) = get("roles") {
        for value in values {
            let role_id = support_int(Some(value));
            if let Some(role_id) = role_id {
                if roles.contains(&role_id) {
                    continue;
                }
                roles.push(role_id);
                if roles.len() >= ROLE_PANEL_MAX_ROLES {
                    break;
                }
            }
        }
    }
    RolePanelSettings {
        enabled,
        panel_channel_id: support_int(get("panel_channel_id")),
        roles,
    }
}

// ---------------------------------------------------------------------
// 付与可否判定（assignable_role_error）
// ---------------------------------------------------------------------

/// 判定に必要なロール側の情報。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoleInfo {
    pub id: i64,
    pub position: i64,
    pub is_default: bool,
    pub managed: bool,
}

/// 判定に必要な Bot 自身の情報。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeInfo {
    pub has_manage_roles: bool,
    pub top_role_id: i64,
    pub top_role_position: i64,
}

/// ロールを付与/解除できない理由を返す（可能なら None）。
pub fn assignable_role_error(
    role: Option<&RoleInfo>,
    me: Option<&MeInfo>,
    action: &str,
) -> Option<String> {
    let role = match role {
        Some(r) => r,
        None => return Some("対象ロールが見つかりません。".to_string()),
    };
    if role.is_default {
        return Some("@everyone ロールは使用できません。".to_string());
    }
    if role.managed {
        return Some("連携サービスが管理するロールは使用できません。".to_string());
    }
    let me = match me {
        Some(m) if m.has_manage_roles => m,
        _ => return Some("Botに「ロールの管理」権限がありません。".to_string()),
    };
    if (role.position, role.id) >= (me.top_role_position, me.top_role_id) {
        return Some(format!(
            "Botより上位、または同順位のロールは{action}できません。"
        ));
    }
    None
}

// ---------------------------------------------------------------------
// パネルでの付与/解除の分岐（handle_role_panel_assign の純粋部）
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum AssignDecision {
    /// パネル停止中
    Disabled(String),
    /// 選択できないロール
    NotSelectable(String),
    /// ロールが見つからない
    RoleNotFound(String),
    /// 付与/解除できない理由
    Blocked(String),
    /// 付与する
    Add,
    /// 解除する
    Remove,
}

pub fn assign_decision(
    settings: &RolePanelSettings,
    role_id: i64,
    role: Option<&RoleInfo>,
    me: Option<&MeInfo>,
    has_role: bool,
) -> AssignDecision {
    if !settings.enabled {
        return AssignDecision::Disabled(
            "現在、このサーバーではロールパネルを停止しています。".to_string(),
        );
    }
    if !settings.roles.contains(&role_id) {
        return AssignDecision::NotSelectable("このロールは現在選択できません。".to_string());
    }
    if role.is_none() {
        return AssignDecision::RoleNotFound("ロールが見つかりません。".to_string());
    }
    let action = if has_role { "解除" } else { "付与" };
    if let Some(error) = assignable_role_error(role, me, action) {
        return AssignDecision::Blocked(error);
    }
    if has_role {
        AssignDecision::Remove
    } else {
        AssignDecision::Add
    }
}

// ---------------------------------------------------------------------
// 一括適用（bulk_role_update の純粋部）
// ---------------------------------------------------------------------

/// 対象モードの表示名。未知モードは None（Python 版は KeyError）。
pub fn target_label(mode: &str) -> Option<&'static str> {
    match mode {
        "humans" => Some("人間のみ"),
        "all" => Some("人間＋BOT"),
        "bots" => Some("BOTのみ"),
        _ => None,
    }
}

/// bulk_role_update 内の対象モード正規化。
pub fn normalize_target_mode(mode: &str) -> &'static str {
    match mode {
        "all" => "all",
        "bots" => "bots",
        _ => "humans",
    }
}

/// 一括適用の対象メンバー1人分。will_fail は Discord 側の付与/解除が
/// 失敗するかどうか（配線側が実行時に決めるため、集計では入力として受ける）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BulkMember {
    pub is_bot: bool,
    pub has_role: bool,
    pub will_fail: bool,
}

/// (適用できた人数, 対象外, 失敗) を数える。
/// role_ok が false（ロール自体が操作不可）の場合は Python 版どおり
/// (0, 0, 総メンバー数) を返す。member_count_hint は guild.member_count
/// （正の int のときだけ採用し、それ以外は members.len()）。
pub fn bulk_update_counts(
    role_ok: bool,
    member_count_hint: Option<i64>,
    members: &[BulkMember],
    adding: bool,
    target_mode: &str,
) -> (i64, i64, i64) {
    if !role_ok {
        let total = match member_count_hint {
            Some(n) if n > 0 => n,
            _ => members.len() as i64,
        };
        return (0, 0, total);
    }
    let mode = normalize_target_mode(target_mode);
    let mut affected = 0i64;
    let mut skipped = 0i64;
    let mut failed = 0i64;
    for member in members {
        if (mode == "humans" && member.is_bot) || (mode == "bots" && !member.is_bot) {
            skipped += 1;
            continue;
        }
        if (adding && member.has_role) || (!adding && !member.has_role) {
            skipped += 1;
            continue;
        }
        if member.will_fail {
            failed += 1;
        } else {
            affected += 1;
        }
    }
    (affected, skipped, failed)
}

/// 一括適用の確認/完了メッセージ文。
pub fn bulk_confirm_description(role_mention: &str, adding: bool, target_mode: &str) -> String {
    let action = if adding { "付与" } else { "剥奪" };
    let label = target_label(target_mode).unwrap_or("");
    format!(
        "{role_mention} をサーバーのメンバーに{action}します。\n対象アカウント: **{label}**\nこの操作は取り消せません。"
    )
}

pub fn bulk_result_description(
    role_mention: &str,
    adding: bool,
    target_mode: &str,
    affected: i64,
    skipped: i64,
    failed: i64,
) -> String {
    let action = if adding { "付与" } else { "剥奪" };
    let label = target_label(target_mode).unwrap_or("");
    format!(
        "対象ロール: {role_mention}\n対象アカウント: **{label}**\n{action}: **{affected}人**\n対象外: **{skipped}人**\n失敗: **{failed}人**"
    )
}

// ---------------------------------------------------------------------
// テスト（期待値は Python 原本を AST 抽出して実行したオラクル）
// ---------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn j(text: &str) -> Json {
        parse_json(text).unwrap()
    }

    #[test]
    fn settings_cases() {
        let raw = j(
            r#"{"enabled": "x", "panel_channel_id": 55, "roles": [1, 2, 2, true, "3", 0, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120, 121, 122, 123, 124, 125, 126, 127, 128, 129, 130, 131, 132, 133, 134, 135, 136, 137, 138, 139]}"#,
        );
        let s = get_role_panel_settings(Some(&raw));
        assert!(s.enabled);
        assert_eq!(s.panel_channel_id, Some(55));
        assert_eq!(s.roles.len(), 25);
        assert_eq!(&s.roles[..3], [1, 2, 0]);
        assert_eq!(s.roles[24], 121);
        let empty = get_role_panel_settings(None);
        assert!(empty.enabled);
        assert!(empty.roles.is_empty());
    }

    fn role(position: i64) -> RoleInfo {
        RoleInfo {
            id: 1000 + position,
            position,
            is_default: false,
            managed: false,
        }
    }

    fn me() -> MeInfo {
        MeInfo {
            has_manage_roles: true,
            top_role_id: 2000,
            top_role_position: 10,
        }
    }

    #[test]
    fn role_error_cases() {
        assert_eq!(
            assignable_role_error(None, Some(&me()), "付与").as_deref(),
            Some("対象ロールが見つかりません。")
        );
        let mut r = role(1);
        r.is_default = true;
        assert_eq!(
            assignable_role_error(Some(&r), Some(&me()), "付与").as_deref(),
            Some("@everyone ロールは使用できません。")
        );
        let mut r = role(1);
        r.managed = true;
        assert_eq!(
            assignable_role_error(Some(&r), Some(&me()), "付与").as_deref(),
            Some("連携サービスが管理するロールは使用できません。")
        );
        let mut m = me();
        m.has_manage_roles = false;
        assert_eq!(
            assignable_role_error(Some(&role(1)), Some(&m), "付与").as_deref(),
            Some("Botに「ロールの管理」権限がありません。")
        );
        assert_eq!(
            assignable_role_error(Some(&role(1)), None, "付与").as_deref(),
            Some("Botに「ロールの管理」権限がありません。")
        );
        // 同順位（position も id も上）→ 不可
        let mut r = role(10);
        r.id = 3000;
        assert_eq!(
            assignable_role_error(Some(&r), Some(&me()), "解除").as_deref(),
            Some("Botより上位、または同順位のロールは解除できません。")
        );
        assert_eq!(
            assignable_role_error(Some(&role(11)), Some(&me()), "付与").as_deref(),
            Some("Botより上位、または同順位のロールは付与できません。")
        );
        assert_eq!(
            assignable_role_error(Some(&role(3)), Some(&me()), "付与"),
            None
        );
    }

    #[test]
    fn assign_decision_cases() {
        let settings = RolePanelSettings {
            enabled: true,
            panel_channel_id: None,
            roles: vec![10, 20],
        };
        assert!(matches!(
            assign_decision(&settings, 10, Some(&role(1)), Some(&me()), false),
            AssignDecision::Add
        ));
        assert!(matches!(
            assign_decision(&settings, 10, Some(&role(1)), Some(&me()), true),
            AssignDecision::Remove
        ));
        assert!(matches!(
            assign_decision(&settings, 99, Some(&role(1)), Some(&me()), false),
            AssignDecision::NotSelectable(_)
        ));
        assert!(matches!(
            assign_decision(&settings, 10, None, Some(&me()), false),
            AssignDecision::RoleNotFound(_)
        ));
        let mut off = settings.clone();
        off.enabled = false;
        assert!(matches!(
            assign_decision(&off, 10, Some(&role(1)), Some(&me()), false),
            AssignDecision::Disabled(_)
        ));
    }

    #[test]
    fn bulk_counts_cases() {
        let members = [
            BulkMember {
                is_bot: false,
                has_role: false,
                will_fail: false,
            }, // 付与成功
            BulkMember {
                is_bot: false,
                has_role: true,
                will_fail: false,
            }, // 対象外
            BulkMember {
                is_bot: true,
                has_role: false,
                will_fail: false,
            }, // humans では対象外
            BulkMember {
                is_bot: false,
                has_role: false,
                will_fail: true,
            }, // 失敗
        ];
        assert_eq!(
            bulk_update_counts(true, None, &members, true, "humans"),
            (1, 2, 1)
        );
        assert_eq!(
            bulk_update_counts(true, None, &members, true, "all"),
            (2, 1, 1)
        );
        assert_eq!(
            bulk_update_counts(true, None, &members, true, "bots"),
            (1, 3, 0)
        );
        assert_eq!(
            bulk_update_counts(true, None, &members, false, "humans"),
            (1, 3, 0)
        );
        // 未知モードは humans に倒れる
        assert_eq!(
            bulk_update_counts(true, None, &members, true, "weird"),
            (1, 2, 1)
        );
        // ロール不可なら (0, 0, 総数)
        assert_eq!(
            bulk_update_counts(false, Some(42), &members, true, "humans"),
            (0, 0, 42)
        );
        assert_eq!(
            bulk_update_counts(false, Some(0), &members, true, "humans"),
            (0, 0, 4)
        );
        assert_eq!(
            bulk_update_counts(false, None, &members, true, "humans"),
            (0, 0, 4)
        );
        assert_eq!(target_label("humans"), Some("人間のみ"));
        assert_eq!(target_label("all"), Some("人間＋BOT"));
        assert_eq!(target_label("bots"), Some("BOTのみ"));
        assert_eq!(target_label("weird"), None);
        assert!(bulk_result_description("<@&1>", true, "humans", 3, 2, 1).contains("付与: **3人**"));
    }
}
