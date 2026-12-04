//! ダッシュボードのページ群。
//!
//! 原本: deshihito/BOT web/app/dashboard/page.tsx、
//! app/dashboard/[guildId]/page.tsx（概要）、同 layout.tsx（サイドバー枠）、
//! app/dashboard/[guildId]/[section]/page.tsx（モジュール設定）。
//! 設定の編集フォーム（SettingsForm）はクライアント部品のため、
//! セクションページでは現在値の読み取り表示＋フォームのプレースホルダに留める
//! （保存は移植済みの PUT /api/dashboard/guilds/{guildId} が担う）。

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
    DashboardContext, GuildRegistryEntry,
};
use crate::db::bot_api::unix_ms_now;
use crate::weblib::dashboard_core::{
    guild_icon_url, is_snowflake, module_enabled, section_categories, section_spec,
    setting_sections, user_avatar_url, SectionSpec,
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

/// 設定値を表示用テキストへ（原本 SettingsForm の初期値の読み取り表示）。
fn format_value(value: &Value) -> String {
    match value {
        Value::Null => "（未設定）".to_string(),
        Value::Bool(b) => {
            if *b {
                "有効".to_string()
            } else {
                "無効".to_string()
            }
        }
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        other => serde_json::to_string_pretty(other).unwrap_or_else(|_| other.to_string()),
    }
}

/// GET /dashboard/{guildId}/{section} （原本: app/dashboard/[guildId]/[section]/page.tsx）
/// 編集フォームはクライアント部品のため、現在値の一覧表示に留める。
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
    // 原本 SettingsForm.tsx の構造（form.settings-form > settings-head + settings-fields）。
    // 編集フォーム自体は WASM 化バッチの担当で、ここでは現在値を同じ構造で読み取り表示する。
    children.push_str("<div class=\"settings-form\">");
    children.push_str(&format!(
        "<div class=\"page-heading compact-heading settings-head\"><div><h2>{}</h2><p class=\"muted\">{}</p></div></div>",
        esc(&spec.label),
        esc(&spec.description)
    ));

    // 現在値（読み取り表示）。保存は API 経由で行う。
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
    children.push_str("<div class=\"settings-fields\">");
    if spec.fields.is_empty() {
        children.push_str(&format!(
            "<div class=\"settings-field\"><label>現在の設定</label><pre>{}</pre></div>",
            esc(&format_value(&Value::Object(values.clone())))
        ));
    } else {
        for field in &spec.fields {
            let value = values.get(&field.name);
            let shown = match value {
                Some(v) => format_value(v),
                None => match &field.default {
                    Some(d) => format!("{}（既定）", format_value(d)),
                    None => "（未設定）".to_string(),
                },
            };
            children.push_str(&format!(
                "<div class=\"settings-field\"><label>{}</label><pre>{}</pre></div>",
                esc(&field.label),
                esc(&shown)
            ));
        }
    }
    children.push_str("</div></div>");
    children.push_str(
        "<p class=\"quiet-note\">設定の編集フォームはクライアント（WASM）化バッチで実装されます。\
保存自体は API（PUT /api/dashboard/guilds/）で提供済みです。</p>",
    );

    let body = guild_shell(&session, &guild, &entry, Some(&spec.section), &children);
    render_page(
        &state,
        &path,
        &dashboard_meta(&format!("{} | AGOBOT", spec.label)),
        user.as_ref(),
        &body,
    )
}
