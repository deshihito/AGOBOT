//! ダッシュボードのページ群。
//!
//! 原本: deshihito/BOT web/app/dashboard/page.tsx、
//! app/dashboard/[guildId]/page.tsx（概要）、同 layout.tsx（サイドバー枠）、
//! app/dashboard/[guildId]/[section]/page.tsx（モジュール設定）。
//! 設定の編集フォーム（SettingsForm）は原本と同じ構造でサーバー描画し、
//! 入力状態と保存は WASM クライアントが担う（保存先は PUT
//! /api/dashboard/guilds/{guildId}、原本どおり）。

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use serde_json::{json, Map, Value};

use super::{
    esc, fmt_num, format_date_time, header_user, redirect_to, render_not_found, render_page,
    PageMeta,
};
use crate::auth::session::{read_cookie, read_session_info, SessionInfo, SESSION_COOKIE};
use crate::dashboard::{
    load_bump_rta_settings, load_guild_registry, load_guild_settings, load_guild_structure,
    DashboardContext, GuildRegistryEntry, GuildStructure,
};
use crate::db::bot_api::unix_ms_now;
use crate::weblib::dashboard_core::{
    guild_icon_url, is_snowflake, module_enabled, section_categories, section_spec,
    section_spec_json, setting_sections, unwrap_id, user_avatar_url, SectionSpec,
};
use crate::AppState;

fn page_session(state: &AppState, headers: &HeaderMap) -> Option<SessionInfo> {
    let cookie_header = headers.get("cookie").and_then(|v| v.to_str().ok());
    read_session_info(
        read_cookie(cookie_header, SESSION_COOKIE).as_deref(),
        state.config.session_secret(),
        unix_ms_now(),
    )
}

fn dashboard_meta(title: &str) -> PageMeta {
    PageMeta {
        title: Some(title.to_string()),
        title_full: true,
        noindex: true,
        ..Default::default()
    }
}

fn dashboard_header(session: &SessionInfo) -> String {
    format!(
        "<div class=\"dashboard-header\"><h1>ダッシュボード</h1>\
<span class=\"user-chip\"><img class=\"user-avatar\" src=\"{}\" alt=\"\" width=\"28\" height=\"28\" />{}</span>\
<form action=\"/api/auth/logout\" method=\"post\"><button type=\"submit\">ログアウト</button></form></div>",
        esc(&user_avatar_url(
            &session.id,
            session.avatar.as_deref()
        )),
        esc(&session.username)
    )
}

/// GET /dashboard （原本: app/dashboard/page.tsx）
pub async fn dashboard_page(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let user = header_user(&state, &headers);
    let Some(session) = page_session(&state, &headers) else {
        return redirect_to("/login");
    };
    let header = dashboard_header(&session);
    let meta = dashboard_meta("ダッシュボード | AGOBOT");

    if session.sid.is_none() {
        let body = format!(
            "<section class=\"dashboard-page\">{header}\
<div class=\"simple-panel\"><h2>サーバー設定には再ログインが必要です</h2>\
<p>サーバー一覧の表示に必要な許可が、今回のログインには含まれていません。</p>\
<p><a class=\"discord-login-button\" href=\"/api/auth/discord/authorize\">Discordでログインし直す</a></p></div>\
<nav class=\"dashboard-list\" aria-label=\"機能\">\
<a href=\"/coder\" class=\"dashboard-card\">AGO Coder</a>\
<a href=\"/commands\" class=\"dashboard-card\">コマンド</a></nav></section>"
        );
        return render_page(&state, "/dashboard", &meta, user.as_ref(), &body);
    }

    let context = state
        .dashboard
        .get_dashboard_context(state.bot_api.as_ref(), &session, unix_ms_now())
        .await;
    let Some(context) = context else {
        let body = format!(
            "<section class=\"dashboard-page\">{header}\
<div class=\"simple-panel\"><h2>サーバー一覧を取得できませんでした</h2>\
<p>Discordとの通信に失敗したか、ログインの有効期限が切れています。ログインし直してください。</p>\
<p><a class=\"discord-login-button\" href=\"/api/auth/discord/authorize\">Discordでログインし直す</a></p></div></section>"
        );
        return render_page(&state, "/dashboard", &meta, user.as_ref(), &body);
    };

    // 登録簿は導入済み表示にだけ使う。失敗しても一覧自体は落とさない（原本どおり）。
    let registry: Option<BTreeMap<String, GuildRegistryEntry>> = match state.bot_api.as_ref() {
        Some(client) => load_guild_registry(client).await.ok(),
        None => None,
    };
    let registry_map: BTreeMap<String, GuildRegistryEntry> = registry.clone().unwrap_or_default();

    let mut body = format!("<section class=\"dashboard-page\">{header}");
    body.push_str(
        "<div class=\"page-heading compact-heading\"><h2>サーバー設定</h2>\
<p class=\"muted\">あなたが管理できるサーバーのうち、AGOBOTが導入されているサーバーの設定を変更できます。保存した設定は1分ほどでBotに反映されます。</p></div>",
    );
    if registry.is_none() {
        body.push_str(
            "<p class=\"login-error\" role=\"alert\">サーバーの導入状況を取得できませんでした。導入状態は未確認として表示しています。時間をおいて開き直してください。</p>",
        );
    }
    if context.guilds.is_empty() {
        let note = if context.total_guilds > 0 {
            format!(
                "Discordで参加中のサーバー {} 件のうち、管理権限（管理者／サーバーの管理）を確認できるサーバーがありませんでした。権限のあるアカウントでログインしているか確認してください。",
                context.total_guilds
            )
        } else {
            "Discordの応答では参加中のサーバーが0件でした。別のアカウントでログインしていないか確認してください。".to_string()
        };
        body.push_str(&format!(
            "<p class=\"muted\">管理できるサーバーがありません。{note}</p>"
        ));
    } else {
        body.push_str("<nav class=\"dashboard-list guild-grid\" aria-label=\"サーバー\">");
        for guild in &context.guilds {
            let entry = registry_map.get(&guild.id);
            let installed = entry.is_some();
            let icon_hash = guild
                .icon
                .as_deref()
                .or(entry.and_then(|e| e.icon.as_deref()));
            let icon = guild_icon_url(&guild.id, icon_hash);
            let icon_html =
                match icon {
                    Some(url) => format!(
                    "<img class=\"guild-icon\" src=\"{}\" alt=\"\" width=\"40\" height=\"40\" />",
                    esc(&url)
                ),
                    None => format!(
                    "<span class=\"guild-icon guild-icon-fallback\" aria-hidden=\"true\">{}</span>",
                    esc(&guild.name.chars().next().map(|c| c.to_string()).unwrap_or_default())
                ),
                };
            let member = match entry {
                Some(entry) => format!(
                    "<span class=\"guild-card-meta\">{} 人</span>",
                    fmt_num(entry.member_count as i64)
                ),
                None => String::new(),
            };
            let card = format!(
                "{icon_html}<span class=\"guild-card-main\"><span>{}</span>{member}</span>\
<span class=\"badge\">{}</span>",
                esc(&guild.name),
                if installed {
                    "設定できます"
                } else {
                    "未導入"
                }
            );
            if installed {
                body.push_str(&format!(
                    "<a href=\"/dashboard/{}\" class=\"dashboard-card guild-card\">{card}</a>",
                    guild.id
                ));
            } else {
                body.push_str(&format!(
                    "<div class=\"dashboard-card guild-card guild-card-disabled\" aria-disabled=\"true\">{card}</div>"
                ));
            }
        }
        body.push_str("</nav>");
    }
    body.push_str(
        "<div class=\"page-heading compact-heading dashboard-subheading\"><h2>その他の機能</h2></div>\
<nav class=\"dashboard-list\" aria-label=\"機能\">\
<a href=\"/dashboard/ads\" class=\"dashboard-card\">サーバー広告の申請</a>\
<a href=\"/coder\" class=\"dashboard-card\">AGO Coder</a>\
<a href=\"/commands\" class=\"dashboard-card\">コマンド</a></nav></section>",
    );
    render_page(&state, "/dashboard", &meta, user.as_ref(), &body)
}

/// ギルド画面の共通前提（原本 [guildId]/layout.tsx + 各ページの認可）。
/// 戻り値: (文脈, ギルド, 登録簿エントリ)。失敗時はリダイレクト/パネル応答。
enum GuildGate {
    Ready(
        Box<(
            DashboardContext,
            crate::weblib::dashboard_core::OAuthGuild,
            GuildRegistryEntry,
        )>,
    ),
    Respond(Response),
}

async fn guild_gate(state: &Arc<AppState>, headers: &HeaderMap, guild_id: &str) -> GuildGate {
    let user = header_user(state, headers);
    let Some(session) = page_session(state, headers) else {
        return GuildGate::Respond(redirect_to("/login"));
    };
    if session.sid.is_none() || !is_snowflake(guild_id) {
        return GuildGate::Respond(redirect_to("/dashboard"));
    }
    let context = state
        .dashboard
        .get_dashboard_context(state.bot_api.as_ref(), &session, unix_ms_now())
        .await;
    let Some(context) = context else {
        return GuildGate::Respond(redirect_to("/dashboard"));
    };
    let Some(guild) = context
        .guilds
        .iter()
        .find(|item| item.id == guild_id)
        .cloned()
    else {
        return GuildGate::Respond(redirect_to("/dashboard"));
    };
    let registry_entry = match state.bot_api.as_ref() {
        Some(client) => load_guild_registry(client)
            .await
            .ok()
            .and_then(|map| map.get(guild_id).cloned()),
        None => None,
    };
    let Some(entry) = registry_entry else {
        // 原本 layout.tsx: 未導入サーバーのパネル。
        let body = format!(
            "<section class=\"dashboard-page\"><div class=\"simple-panel\">\
<h1>{}</h1><p>このサーバーにはAGOBOTがまだ導入されていません。導入後に設定できるようになります。</p>\
<p><a href=\"/dashboard\">ダッシュボードへ戻る</a></p></div></section>",
            esc(&guild.name)
        );
        return GuildGate::Respond(render_page(
            state,
            &format!("/dashboard/{guild_id}"),
            &dashboard_meta("サーバー設定 | AGOBOT"),
            user.as_ref(),
            &body,
        ));
    };
    GuildGate::Ready(Box::new((context, guild, entry)))
}

/// サイドバー付きのギルド画面枠（原本 [guildId]/layout.tsx）。
fn guild_shell(
    session: &SessionInfo,
    guild: &crate::weblib::dashboard_core::OAuthGuild,
    entry: &GuildRegistryEntry,
    current_section: Option<&str>,
    children: &str,
) -> String {
    let icon_hash = entry.icon.as_deref().or(guild.icon.as_deref());
    let icon_html = match guild_icon_url(&guild.id, icon_hash) {
        Some(url) => format!(
            "<img class=\"guild-icon\" src=\"{}\" alt=\"\" width=\"36\" height=\"36\" />",
            esc(&url)
        ),
        None => format!(
            "<span class=\"guild-icon guild-icon-fallback\" aria-hidden=\"true\">{}</span>",
            esc(&guild
                .name
                .chars()
                .next()
                .map(|c| c.to_string())
                .unwrap_or_default())
        ),
    };
    // 原本 SidebarNav.tsx: 先頭に「概要」、グループは side-group、現在地は
    // side-item-active（原本は usePathname で判定、ここでは current_section で判定）。
    let mut nav = String::new();
    let overview_class = if current_section.is_none() {
        "side-item side-item-active"
    } else {
        "side-item"
    };
    nav.push_str(&format!(
        "<a href=\"/dashboard/{}\" class=\"{overview_class}\">概要</a>",
        guild.id
    ));
    for category in section_categories() {
        nav.push_str(&format!(
            "<div class=\"side-group\"><p class=\"side-group-label\">{}</p>",
            esc(&category.label)
        ));
        for name in &category.sections {
            if let Some(spec) = section_spec(name) {
                let class = if current_section == Some(spec.section.as_str()) {
                    "side-item side-item-active"
                } else {
                    "side-item"
                };
                nav.push_str(&format!(
                    "<a href=\"/dashboard/{}/{}\" class=\"{class}\">{}</a>",
                    guild.id,
                    spec.section,
                    esc(&spec.label)
                ));
            }
        }
        nav.push_str("</div>");
    }
    format!(
        "<section class=\"dashboard-page\">\
<p class=\"breadcrumbs\"><a href=\"/dashboard\">ダッシュボード</a> / {}</p>\
<div class=\"dashboard-header\"><h1 class=\"guild-title\">{icon_html}<span class=\"guild-name\">{}</span></h1>\
<span class=\"user-chip\"><img class=\"user-avatar\" src=\"{}\" alt=\"\" width=\"28\" height=\"28\" />{}</span>\
<form action=\"/api/auth/logout\" method=\"post\"><button type=\"submit\">ログアウト</button></form></div>\
<div class=\"dash-shell\"><nav class=\"dash-sidebar\" aria-label=\"モジュール一覧\">{nav}</nav>\
<div class=\"dash-main\">{children}</div></div></section>",
        esc(&guild.name),
        esc(&guild.name),
        esc(&user_avatar_url(&session.id, session.avatar.as_deref())),
        esc(&session.username)
    )
}

/// bump_rta の取得失敗時の既定値（原本 [guildId]/page.tsx のフォールバック）。
fn bump_raw() -> Value {
    json!({ "notifications_enabled": true, "role_id": null })
}

/// GET /dashboard/{guildId} （原本: app/dashboard/[guildId]/page.tsx）
pub async fn guild_overview_page(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(guild_id): Path<String>,
) -> Response {
    let user = header_user(&state, &headers);
    let (context, guild, entry) = match guild_gate(&state, &headers, &guild_id).await {
        GuildGate::Ready(boxed) => *boxed,
        GuildGate::Respond(response) => return response,
    };
    let _ = context;
    let Some(session) = page_session(&state, &headers) else {
        return redirect_to("/login");
    };
    let Some(client) = state.bot_api.as_ref() else {
        return redirect_to("/dashboard");
    };
    let settings = load_guild_settings(client, &guild_id)
        .await
        .unwrap_or_default();
    let bump = load_bump_rta_settings(client, &guild_id).await.ok();
    let bump_value = match &bump {
        Some(bump) => json!({
            "notifications_enabled": bump.notifications_enabled,
            "role_id": bump.role_id,
        }),
        None => bump_raw(),
    };
    let structure = load_guild_structure(client, &guild_id).await.ok().flatten();
    let structure_updated = structure.and_then(|s| s.updated_at);

    let raw_for = |spec: &SectionSpec| -> Option<Value> {
        if spec.external.as_deref() == Some("bump_rta") {
            Some(bump_value.clone())
        } else {
            settings.get(&spec.section).cloned()
        }
    };
    let sections = setting_sections();
    let enabled_count = sections
        .iter()
        .filter(|spec| module_enabled(spec, raw_for(spec).as_ref()))
        .count();

    let mut children = String::from("<div class=\"overview\"><div class=\"summary-grid\">");
    children.push_str(&format!(
        "<div class=\"summary-card\"><p class=\"summary-label\">メンバー数</p>\
<p class=\"summary-value\">{}</p></div>",
        fmt_num(entry.member_count as i64)
    ));
    children.push_str(&format!(
        "<div class=\"summary-card\"><p class=\"summary-label\">有効なモジュール</p>\
<p class=\"summary-value\">{} / {}</p></div>",
        enabled_count,
        sections.len()
    ));
    let structure_text = match &structure_updated {
        Some(at) => format!("{} 時点", format_date_time(at)),
        None => "未取得（ID入力で設定できます）".to_string(),
    };
    children.push_str(&format!(
        "<div class=\"summary-card\"><p class=\"summary-label\">チャンネル・ロール一覧</p>\
<p class=\"summary-value summary-value-small\">{}</p></div>",
        esc(&structure_text)
    ));
    children.push_str(
        "</div><p class=\"muted\">設定の保存は約60秒でBotに反映されます。左のメニューからモジュールごとに設定できます。</p>",
    );

    const SHORTCUTS: [&str; 6] = [
        "assist_automod",
        "assist_welcome",
        "assist_leveling",
        "assist_reactionroles",
        "ticket",
        "bump_rta",
    ];
    children
        .push_str("<h2 class=\"overview-heading\">よく使う設定</h2><div class=\"shortcut-grid\">");
    for name in SHORTCUTS {
        if let Some(spec) = section_spec(name) {
            let on = module_enabled(&spec, raw_for(&spec).as_ref());
            children.push_str(&format!(
                "<a href=\"/dashboard/{}/{}\" class=\"shortcut-card\"><span>{}</span>\
<span class=\"{}\">{}</span></a>",
                guild_id,
                spec.section,
                esc(&spec.label),
                if on { "badge badge-on" } else { "badge" },
                if on { "有効" } else { "無効" }
            ));
        }
    }
    children.push_str("</div>");

    for category in section_categories() {
        children.push_str(&format!(
            "<div><h2 class=\"overview-heading\">{}</h2><ul class=\"module-status-list\">",
            esc(&category.label)
        ));
        for name in &category.sections {
            if let Some(spec) = section_spec(name) {
                let on = module_enabled(&spec, raw_for(&spec).as_ref());
                children.push_str(&format!(
                    "<li><a href=\"/dashboard/{}/{}\">{}</a><span class=\"{}\">{}</span></li>",
                    guild_id,
                    spec.section,
                    esc(&spec.label),
                    if on { "badge badge-on" } else { "badge" },
                    if on { "有効" } else { "無効" }
                ));
            }
        }
        children.push_str("</ul></div>");
    }
    children.push_str("</div>");

    let body = guild_shell(&session, &guild, &entry, None, &children);
    render_page(
        &state,
        &format!("/dashboard/{guild_id}"),
        &dashboard_meta("サーバー概要 | AGOBOT"),
        user.as_ref(),
        &body,
    )
}

/// JS の数値→文字列（整数は小数点なし）。
fn js_num_string(value: f64) -> String {
    if value == value.trunc() && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

// 設定フォームの初期値変換（原本 SettingsForm.tsx の initial* 群と WASM
// クライアント settings_form の移植と同一規則。ここはコントロールの
// 初期表示値のためだけに使う）。

fn form_initial_text(value: &Value) -> String {
    let unwrapped = unwrap_id(value);
    if !unwrapped.is_empty() {
        return unwrapped;
    }
    value.as_str().unwrap_or_default().to_string()
}

fn form_initial_list(value: &Value) -> String {
    let Some(items) = value.as_array() else {
        return String::new();
    };
    items
        .iter()
        .map(unwrap_id)
        .filter(|item| !item.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn form_initial_rate_map(value: &Value) -> String {
    let Some(map) = value.as_object() else {
        return String::new();
    };
    let mut lines = Vec::new();
    for (key, rate) in map {
        if let Some(rate) = rate.as_object() {
            if let (Some(count), Some(window)) = (
                rate.get("count").and_then(|v| v.as_f64()),
                rate.get("window_seconds").and_then(|v| v.as_f64()),
            ) {
                lines.push(format!(
                    "{key} {} {}",
                    js_num_string(count),
                    js_num_string(window)
                ));
            }
        }
    }
    lines.join("\n")
}

fn form_initial_emoji_role_map(value: &Value) -> String {
    let Some(map) = value.as_object() else {
        return String::new();
    };
    map.iter()
        .map(|(emoji, role)| format!("{emoji}={}", unwrap_id(role)))
        .filter(|line| !line.ends_with('='))
        .collect::<Vec<_>>()
        .join("\n")
}

fn form_initial_level_role_map(value: &Value) -> String {
    let Some(map) = value.as_object() else {
        return String::new();
    };
    let mut entries: Vec<(&String, &Value)> = map.iter().collect();
    entries.sort_by(|a, b| {
        let na = a.0.parse::<f64>().unwrap_or(f64::NAN);
        let nb = b.0.parse::<f64>().unwrap_or(f64::NAN);
        na.partial_cmp(&nb).unwrap_or(std::cmp::Ordering::Equal)
    });
    entries
        .iter()
        .map(|(level, role)| format!("{level}={}", unwrap_id(role)))
        .filter(|line| !line.ends_with('='))
        .collect::<Vec<_>>()
        .join("\n")
}

fn form_initial_schedule_list(value: &Value) -> String {
    let Some(items) = value.as_array() else {
        return String::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let time = item.get("time")?.as_str()?;
            let message = item.get("message")?.as_str()?;
            Some(format!("{time} {message}"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn form_initial_bot_rule_map(section_values: &Map<String, Value>) -> String {
    let mut lines = Vec::new();
    for (bot_id, entry) in section_values {
        let channels: Vec<String> = entry
            .get("allowed_channel_ids")
            .and_then(|v| v.as_array())
            .map(|items| {
                items
                    .iter()
                    .map(unwrap_id)
                    .filter(|item| !item.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        if channels.is_empty() {
            continue;
        }
        let unwrapped = unwrap_id(&Value::String(bot_id.clone()));
        let id = if unwrapped.is_empty() {
            bot_id.clone()
        } else {
            unwrapped
        };
        let mut line = format!("{id} {}", channels.join(","));
        if let Some(rate) = entry.get("rate").and_then(|v| v.as_object()) {
            if let (Some(count), Some(window)) = (
                rate.get("count").and_then(|v| v.as_f64()),
                rate.get("window_seconds").and_then(|v| v.as_f64()),
            ) {
                line.push_str(&format!(
                    " {} {}",
                    js_num_string(count),
                    js_num_string(window)
                ));
            }
        }
        lines.push(line);
    }
    lines.join("\n")
}

fn option_value_string(option: &Value) -> String {
    match option.get("value") {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => js_num_string(number.as_f64().unwrap_or(0.0)),
        Some(Value::Bool(on)) => if *on { "true" } else { "false" }.to_string(),
        _ => String::new(),
    }
}

/// フィールドの初期テキスト（原本 SettingsForm の useState 初期化の文字列分）。
fn field_initial_text(field: &Value, values: &Map<String, Value>) -> String {
    let name = field.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let kind = field.get("type").and_then(|v| v.as_str()).unwrap_or("");
    let raw = values.get(name).cloned().unwrap_or(Value::Null);
    let default = field.get("default").cloned().unwrap_or(Value::Null);
    match kind {
        "role_list" | "id_list" => form_initial_list(&raw),
        "rate_map" => form_initial_rate_map(&raw),
        "emoji_role_map" => form_initial_emoji_role_map(&raw),
        "level_role_map" => form_initial_level_role_map(&raw),
        "schedule_list" => form_initial_schedule_list(&raw),
        "bot_rule_map" => form_initial_bot_rule_map(values),
        "text_list" => match raw.as_array() {
            Some(items) => items
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
            None => String::new(),
        },
        "number" | "enum_number" => {
            if let Some(number) = raw.as_f64() {
                js_num_string(number)
            } else if let Some(number) = default.as_f64() {
                js_num_string(number)
            } else {
                String::new()
            }
        }
        "enum" => {
            if let Some(text) = raw.as_str() {
                text.to_string()
            } else if let Some(text) = default.as_str() {
                text.to_string()
            } else {
                field
                    .get("options")
                    .and_then(|v| v.as_array())
                    .and_then(|options| options.first())
                    .map(option_value_string)
                    .unwrap_or_default()
            }
        }
        "preset" => {
            let first_option = field
                .get("options")
                .and_then(|v| v.as_array())
                .and_then(|options| options.first())
                .map(option_value_string)
                .unwrap_or_default();
            if let Some(presets) = field.get("presetValues").and_then(|v| v.as_object()) {
                for (name, preset) in presets {
                    let Some(entries) = preset.as_object() else {
                        continue;
                    };
                    if entries
                        .iter()
                        .all(|(key, value)| values.get(key) == Some(value))
                    {
                        return name.clone();
                    }
                }
            }
            first_option
        }
        "text" => {
            if let Some(text) = raw.as_str() {
                text.to_string()
            } else if let Some(text) = default.as_str() {
                text.to_string()
            } else {
                String::new()
            }
        }
        _ => form_initial_text(&raw),
    }
}

fn field_initial_bool(field: &Value, values: &Map<String, Value>) -> bool {
    let name = field.get("name").and_then(|v| v.as_str()).unwrap_or("");
    match values.get(name) {
        Some(Value::Bool(on)) => *on,
        _ => field.get("default") == Some(&Value::Bool(true)),
    }
}

fn split_ws_comma(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_whitespace() || ch == ',' {
            if !current.is_empty() {
                out.push(std::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn structure_json(structure: Option<&GuildStructure>) -> Value {
    match structure {
        Some(structure) => json!({
            "channels": structure.channels.iter()
                .map(|(id, name, ty)| json!({"id": id, "name": name, "type": ty}))
                .collect::<Vec<_>>(),
            "roles": structure.roles.iter()
                .map(|(id, name)| json!({"id": id, "name": name}))
                .collect::<Vec<_>>(),
            "bots": structure.bots.iter()
                .map(|(id, name)| json!({"id": id, "name": name}))
                .collect::<Vec<_>>(),
        }),
        None => Value::Null,
    }
}

/// 設定フォームの描画（原本 SettingsForm.tsx の JSX と同じ構造）。
/// 入力の保持と保存は WASM クライアント（settings_form）が担う。
fn settings_form_html(
    spec_json: &Value,
    values: &Map<String, Value>,
    structure: Option<&GuildStructure>,
    guild_id: &str,
) -> String {
    let section = spec_json
        .get("section")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let label = spec_json
        .get("label")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let description = spec_json
        .get("description")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let fields: Vec<&Value> = spec_json
        .get("fields")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().collect())
        .unwrap_or_default();
    let toggle = fields.iter().find(|field| {
        field.get("type").and_then(|v| v.as_str()) == Some("bool")
            && matches!(
                field.get("name").and_then(|v| v.as_str()),
                Some("enabled") | Some("notifications_enabled") | Some("welcome_enabled")
            )
    });
    let toggle_on = toggle.map(|field| field_initial_bool(field, values));
    let toggle_name = toggle
        .and_then(|field| field.get("name"))
        .and_then(|v| v.as_str());

    let payload = json!({
        "guildId": guild_id,
        "section": section,
        "spec": spec_json,
        "initial": Value::Object(values.clone()),
        "structure": structure_json(structure),
    });
    let mut out = format!(
        "<script type=\"application/json\" data-settings-payload=\"1\">{}</script>",
        payload.to_string().replace("</", "<\\/")
    );
    out.push_str("<form class=\"settings-form\" data-settings-form=\"1\">");
    out.push_str(&format!(
        "<div class=\"page-heading compact-heading settings-head\"><div><h2>{}</h2>\
<p class=\"muted\">{}</p></div>",
        esc(label),
        esc(description)
    ));
    if let (Some(field), Some(on)) = (toggle, toggle_on) {
        let name = field.get("name").and_then(|v| v.as_str()).unwrap_or("");
        out.push_str(&format!(
            "<label class=\"module-toggle\"><input type=\"checkbox\" data-field=\"{}\" \
data-kind=\"bool\" data-toggle=\"1\"{} /><span>{}</span></label>",
            esc(name),
            if on { " checked" } else { "" },
            if on { "有効" } else { "無効" }
        ));
    }
    out.push_str("</div>");
    out.push_str(&format!(
        "<div class=\"{}\">",
        if toggle_on == Some(false) {
            "settings-fields module-off"
        } else {
            "settings-fields"
        }
    ));

    // チャンネル種別の絞り込み（原本 channelOptions）。
    fn filtered_channels<'a>(
        structure: Option<&'a GuildStructure>,
        kind: Option<&str>,
    ) -> Vec<&'a (String, String, f64)> {
        let types: &[f64] = match kind {
            Some("voice") => &[2.0, 13.0],
            Some("category") => &[4.0],
            _ => &[0.0, 5.0, 15.0, 16.0],
        };
        match structure {
            Some(structure) => structure
                .channels
                .iter()
                .filter(|(_, _, ty)| types.contains(ty))
                .collect(),
            None => Vec::new(),
        }
    }
    fn filtered_roles<'a>(
        structure: Option<&'a GuildStructure>,
        guild_id: &str,
    ) -> Vec<&'a (String, String)> {
        match structure {
            Some(structure) => structure
                .roles
                .iter()
                .filter(|(id, _)| id != guild_id)
                .collect(),
            None => Vec::new(),
        }
    }

    for field in &fields {
        let name = field.get("name").and_then(|v| v.as_str()).unwrap_or("");
        if Some(name) == toggle_name {
            continue;
        }
        let kind = field.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let field_label = field.get("label").and_then(|v| v.as_str()).unwrap_or("");
        let field_desc = field.get("description").and_then(|v| v.as_str());
        out.push_str("<div class=\"settings-field\">");
        if kind == "bool" {
            out.push_str(&format!(
                "<label class=\"settings-check\"><input type=\"checkbox\" data-field=\"{}\" \
data-kind=\"bool\"{} /><span>{}</span></label>",
                esc(name),
                if field_initial_bool(field, values) {
                    " checked"
                } else {
                    ""
                },
                esc(field_label)
            ));
        } else {
            let id = format!("{section}-{name}");
            out.push_str(&format!(
                "<label for=\"{}\">{}</label>",
                esc(&id),
                esc(field_label)
            ));
            if kind == "bot_rule_map" {
                if let Some(structure) = structure {
                    if !structure.bots.is_empty() {
                        let bots = structure
                            .bots
                            .iter()
                            .map(|(id, name)| format!("{name}（{id}）"))
                            .collect::<Vec<_>>()
                            .join("、");
                        out.push_str(&format!(
                            "<p class=\"settings-note\">サーバー内のBot: {}</p>",
                            esc(&bots)
                        ));
                    }
                }
            }
            let current = field_initial_text(field, values);
            let data_attrs = format!("data-field=\"{}\" data-kind=\"{}\"", esc(name), esc(kind));
            match kind {
                "enum" | "enum_number" | "preset" => {
                    out.push_str(&format!("<select id=\"{}\" {data_attrs}>", esc(&id)));
                    if let Some(options) = field.get("options").and_then(|v| v.as_array()) {
                        for option in options {
                            let value = option_value_string(option);
                            let option_label =
                                option.get("label").and_then(|v| v.as_str()).unwrap_or("");
                            out.push_str(&format!(
                                "<option value=\"{}\"{}>{}</option>",
                                esc(&value),
                                if value == current { " selected" } else { "" },
                                esc(option_label)
                            ));
                        }
                    }
                    out.push_str("</select>");
                }
                "channel"
                    if structure.is_some()
                        && !filtered_channels(
                            structure,
                            field.get("channelKind").and_then(|v| v.as_str()),
                        )
                        .is_empty() =>
                {
                    let channels = filtered_channels(
                        structure,
                        field.get("channelKind").and_then(|v| v.as_str()),
                    );
                    out.push_str(&format!("<select id=\"{}\" {data_attrs}>", esc(&id)));
                    out.push_str("<option value=\"\">未設定</option>");
                    let mut found = false;
                    for (ch_id, ch_name, _) in &channels {
                        if *ch_id == current {
                            found = true;
                        }
                        out.push_str(&format!(
                            "<option value=\"{}\"{}>#{}</option>",
                            esc(ch_id),
                            if *ch_id == current { " selected" } else { "" },
                            esc(ch_name)
                        ));
                    }
                    if !current.is_empty() && !found {
                        out.push_str(&format!(
                            "<option value=\"{}\" selected>（一覧にないID: {}）</option>",
                            esc(&current),
                            esc(&current)
                        ));
                    }
                    out.push_str("</select>");
                }
                "role"
                    if structure.is_some() && !filtered_roles(structure, guild_id).is_empty() =>
                {
                    let roles = filtered_roles(structure, guild_id);
                    out.push_str(&format!("<select id=\"{}\" {data_attrs}>", esc(&id)));
                    out.push_str("<option value=\"\">未設定</option>");
                    let mut found = false;
                    for (role_id, role_name) in &roles {
                        if *role_id == current {
                            found = true;
                        }
                        out.push_str(&format!(
                            "<option value=\"{}\"{}>{}</option>",
                            esc(role_id),
                            if *role_id == current { " selected" } else { "" },
                            esc(role_name)
                        ));
                    }
                    if !current.is_empty() && !found {
                        out.push_str(&format!(
                            "<option value=\"{}\" selected>（一覧にないID: {}）</option>",
                            esc(&current),
                            esc(&current)
                        ));
                    }
                    out.push_str("</select>");
                }
                "role_list"
                    if structure.is_some() && !filtered_roles(structure, guild_id).is_empty() =>
                {
                    let roles = filtered_roles(structure, guild_id);
                    let size = (roles.len()).clamp(3, 8);
                    let picked = split_ws_comma(&current);
                    out.push_str(&format!(
                        "<select id=\"{}\" {data_attrs} multiple size=\"{size}\">",
                        esc(&id)
                    ));
                    for (role_id, role_name) in &roles {
                        out.push_str(&format!(
                            "<option value=\"{}\"{}>{}</option>",
                            esc(role_id),
                            if picked.iter().any(|p| p == role_id) {
                                " selected"
                            } else {
                                ""
                            },
                            esc(role_name)
                        ));
                    }
                    out.push_str("</select>");
                }
                _ if matches!(
                    kind,
                    "role_list"
                        | "id_list"
                        | "text_list"
                        | "rate_map"
                        | "bot_rule_map"
                        | "emoji_role_map"
                        | "level_role_map"
                        | "schedule_list"
                ) || field.get("multiline") == Some(&Value::Bool(true)) =>
                {
                    let rows = match kind {
                        "role_list" | "id_list" | "rate_map" | "bot_rule_map"
                        | "emoji_role_map" | "level_role_map" | "schedule_list" => 4,
                        _ => 3,
                    };
                    let placeholder = match kind {
                        "role_list" => " placeholder=\"ロールIDを1行に1つずつ\"",
                        "id_list" => " placeholder=\"IDを1行に1つずつ\"",
                        _ => "",
                    };
                    out.push_str(&format!(
                        "<textarea id=\"{}\" {data_attrs} rows=\"{rows}\"{placeholder}>{}</textarea>",
                        esc(&id),
                        esc(&current)
                    ));
                }
                _ => {
                    let input_type = if kind == "number" { "number" } else { "text" };
                    let inputmode = if matches!(kind, "channel" | "role" | "message") {
                        " inputmode=\"numeric\""
                    } else {
                        ""
                    };
                    let placeholder = match kind {
                        "channel" => " placeholder=\"チャンネルID（空欄で未設定）\"",
                        "role" => " placeholder=\"ロールID（空欄で未設定）\"",
                        "message" => " placeholder=\"メッセージID（空欄で未設定）\"",
                        _ => "",
                    };
                    out.push_str(&format!(
                        "<input id=\"{}\" {data_attrs} type=\"{input_type}\"{inputmode} \
value=\"{}\"{} />",
                        esc(&id),
                        esc(&current),
                        placeholder
                    ));
                }
            }
        }
        if let Some(desc) = field_desc {
            if !desc.is_empty() {
                out.push_str(&format!("<p class=\"settings-note\">{}</p>", esc(desc)));
            }
        }
        out.push_str("</div>");
    }
    out.push_str("</div>");
    out.push_str(
        "<div class=\"settings-actions\"><button type=\"submit\">保存する</button></div></form>",
    );
    out
}

/// GET /dashboard/{guildId}/{section} （原本: app/dashboard/[guildId]/[section]/page.tsx）
/// 設定フォームは原本 SettingsForm と同じ構造で描画し、保存は WASM が担う。
pub async fn guild_section_page(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((guild_id, section)): Path<(String, String)>,
) -> Response {
    let user = header_user(&state, &headers);
    let path = format!("/dashboard/{guild_id}/{section}");
    let Some(spec) = section_spec(&section) else {
        return render_not_found(&state, &path, user.as_ref());
    };
    let (_context, guild, entry) = match guild_gate(&state, &headers, &guild_id).await {
        GuildGate::Ready(boxed) => *boxed,
        GuildGate::Respond(response) => return response,
    };
    let Some(session) = page_session(&state, &headers) else {
        return redirect_to("/login");
    };
    let client = state.bot_api.as_ref();
    let structure = match client {
        Some(client) => load_guild_structure(client, &guild_id).await.ok().flatten(),
        None => None,
    };

    let mut children = String::new();
    if let Some(structure) = &structure {
        if let Some(at) = &structure.updated_at {
            children.push_str(&format!(
                "<p class=\"muted\">チャンネル・ロールの一覧は {} 時点の情報です（1時間ごとに更新されます）。</p>",
                esc(&format_date_time(at))
            ));
        }
    }
    // 現在値（原本 [section]/page.tsx の initial）。
    let values: Map<String, Value> = if spec.external.as_deref() == Some("bump_rta") {
        match client {
            Some(client) => match load_bump_rta_settings(client, &guild_id).await {
                Ok(bump) => {
                    let mut map = Map::new();
                    map.insert(
                        "notifications_enabled".to_string(),
                        Value::Bool(bump.notifications_enabled),
                    );
                    map.insert(
                        "role_id".to_string(),
                        bump.role_id.map(Value::String).unwrap_or(Value::Null),
                    );
                    map
                }
                Err(_) => Map::new(),
            },
            None => Map::new(),
        }
    } else {
        match client {
            Some(client) => {
                let settings = load_guild_settings(client, &guild_id)
                    .await
                    .unwrap_or_default();
                match settings.get(&spec.section) {
                    Some(Value::Object(map)) => map.clone(),
                    _ => Map::new(),
                }
            }
            None => Map::new(),
        }
    };
    // 原本 SettingsForm と同じ構造のフォームを描画する（操作・保存は WASM）。
    let spec_json = section_spec_json(&section).unwrap_or(Value::Null);
    children.push_str(&settings_form_html(
        &spec_json,
        &values,
        structure.as_ref(),
        &guild_id,
    ));

    let body = guild_shell(&session, &guild, &entry, Some(&spec.section), &children);
    render_page(
        &state,
        &path,
        &dashboard_meta(&format!("{} | AGOBOT", spec.label)),
        user.as_ref(),
        &body,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn settings_form_renders_original_structure() {
        let spec = json!({
            "section": "general",
            "label": "一般",
            "description": "基本設定",
            "fields": [
                {"name": "enabled", "type": "bool", "label": "有効化"},
                {"name": "notice_channel_id", "type": "channel", "label": "通知チャンネル"},
                {"name": "mode", "type": "enum", "label": "モード",
                 "options": [{"value": "a", "label": "A"}, {"value": "b", "label": "B"}]},
                {"name": "note", "type": "text", "label": "メモ", "description": "補足"}
            ]
        });
        let mut values = Map::new();
        values.insert("enabled".to_string(), Value::Bool(true));
        values.insert(
            "notice_channel_id".to_string(),
            Value::String("#int:123".to_string()),
        );
        values.insert("mode".to_string(), Value::String("b".to_string()));
        let html = settings_form_html(&spec, &values, None, "999");
        // トグルは head 側へ分離され、対象フィールドは一覧に出ない。
        assert!(html.contains("data-settings-form=\"1\""));
        assert!(html.contains("data-toggle=\"1\""));
        assert!(html.contains("<span>有効</span>"));
        // channel は構造なしでは ID 入力（inputmode numeric）。
        assert!(html.contains("id=\"general-notice_channel_id\""));
        assert!(html.contains("inputmode=\"numeric\""));
        assert!(html.contains("value=\"123\""));
        // enum は選択肢ラベル付き select で現在値が選択される。
        assert!(html.contains("<option value=\"b\" selected>B</option>"));
        // 説明は settings-note。
        assert!(html.contains("<p class=\"settings-note\">補足</p>"));
        // WASM 用 payload が埋まる。
        assert!(html.contains("data-settings-payload=\"1\""));
        assert!(html.contains("\"guildId\":\"999\""));
    }
}
