//! 静的・準静的ページ群（運営者情報・FAQ・規約類・コマンド解説・人狼図鑑ほか）。
//!
//! 原本: deshihito/BOT web/app/ 配下の各 page.tsx。
//! - about / faq / credits / terms / privacy / intents: 原本の文面をそのまま写す。
//! - features: 紹介文とコマンド別セクションまで（ジャンル絞り込みの
//!   FeaturesExplorer はクライアント部品のため対象外）。
//! - commands / commands/{command} / commands/{command}/{genre}:
//!   生成データ（action-guides.json の実物）＋サイト側上書き表で合成する。
//! - jinrou/roles: 役職データは jinrou_roles_data（原本 TS から機械抽出）。

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use serde::Deserialize;

use super::guides::{
    command_genres, get_command_guide, get_genre_guide, COMMAND_GUIDES, TOTAL_FUNCTIONS,
};
use super::jinrou_roles_data::{find_role, JINROU_ROLES};
use super::{
    breadcrumbs_labels, current_user, esc, facts_strip, header_user, redirect_to, render_not_found,
    render_page, PageMeta,
};
use crate::weblib::site::SUPPORT_SERVER_URL;
use crate::AppState;

fn meta(title: &str, description: &str, canonical: &str) -> PageMeta {
    PageMeta {
        title: Some(title.to_string()),
        description: Some(description.to_string()),
        canonical: Some(canonical.to_string()),
        ..Default::default()
    }
}

fn support_link() -> String {
    format!(
        "<a href=\"{}\" target=\"_blank\" rel=\"noreferrer\">サポートサーバー</a>",
        esc(SUPPORT_SERVER_URL)
    )
}

/// GET /about （原本: app/about/page.tsx）
pub async fn about_page(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let body = format!(
        "<article class=\"legal-page\">{}\
<h1>運営者情報</h1>\
<h2>サービス概要</h2>\
<p>AGOBOTは、Discordサーバー向けの多機能Botと、その関連ウェブサイトからなるサービスです。\
ゲーム、音楽とボイスチャンネル、コイン経済、サーバー運営の支援、AIツールなど、\
Discordの中での活動に使う機能をひとつのBotにまとめ、無料で提供しています。\
本ページでは、本サービスの運営者と運営方針を公開しています。</p>\
<h2>運営者</h2><p>運営者：Luna</p>\
<p>本サービスは、運営者 Luna が企画・開発・運営しています。利用者の情報の取り扱いに\
ついては<a href=\"/privacy\">プライバシーポリシー</a>に、利用条件については\
<a href=\"/terms\">利用規約</a>に定めています。</p>\
<h2>運営方針</h2><ul>\
<li>使いたいことを、ひとつのBotでまかなえるようにすること</li>\
<li>機能は無料で提供し、Discordの中だけで完結する形を保つこと</li>\
<li>利用者からの報告や要望をもとに、継続的に改善すること</li>\
<li>利用者の情報を必要最小限の範囲で取り扱い、その内容を公開すること</li></ul>\
<h2>お問い合わせ</h2>\
<p>本サービスに関するお問い合わせ、障害の報告、ご要望は、公式の{}（Discord）で受け付けています。\
導入や使い方については<a href=\"/faq\">よくある質問</a>もあわせてご覧ください。</p></article>",
        breadcrumbs_labels(&[("運営者情報", None)]),
        support_link()
    );
    render_page(
        &state,
        "/about",
        &meta(
            "運営者情報",
            "AGOBOTの運営者情報です。運営者、サービス概要、運営方針、お問い合わせ先を掲載しています。",
            "/about",
        ),
        header_user(&state, &headers).as_ref(),
        &body,
    )
}

/// GET /faq （原本: app/faq/page.tsx。アコーディオンは details/summary で代替）
pub async fn faq_page(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let support = support_link();
    let items: [(&str, String); 9] = [
        (
            "AGOBOT の導入方法を教えてください。",
            "<p>このサイトの「Discordに追加」ボタンから、追加したいサーバーを選ぶだけで導入できます。\
招待リンクには Bot の動作に必要な権限が含まれているので、追加の画面でそのまま許可してください。</p>"
                .to_string(),
        ),
        (
            "料金はかかりますか？",
            "<p>無料で使えます。機能の利用に追加の課金はありません。</p>".to_string(),
        ),
        (
            "導入や設定には、どんな権限が必要ですか？",
            "<p>Bot の追加には、そのサーバーの管理権限（サーバー管理または管理者）が必要です。\
サーバー設定を変更するダッシュボードも、同じく管理権限を持つメンバーだけが利用できます。</p>"
                .to_string(),
        ),
        (
            "ダッシュボードでは何ができますか？",
            "<p>ブラウザから AGOBOT のサーバー設定を確認・変更できます。Discord \
アカウントでログインすると、管理権限を持つサーバーの一覧が表示され、\
サーバーごとに設定画面を開けます。</p>"
                .to_string(),
        ),
        (
            "コマンドの使い方を知りたいです。",
            "<p><a href=\"/commands\">コマンド</a> のページに、コマンドごとの使い方ガイドがあります。\
全機能の紹介は <a href=\"/features\">機能紹介</a> にまとめています。\
Discord の中では <code>/quick</code> から全機能を検索して、そのまま実行することもできます。</p>"
                .to_string(),
        ),
        (
            "ゲームは Discord の外でも遊べますか？",
            "<p><a href=\"/games\">ゲーム</a> のページから、ブラウザでそのまま遊べます。\
Discord のボイスチャンネルでアクティビティとして起動して遊ぶこともできます。</p>"
                .to_string(),
        ),
        (
            "Bot が反応しないときは、どうすればいいですか？",
            format!(
                "<p>まず <a href=\"/status\">ステータス</a> のページで、Bot \
の稼働状況を確認してください。稼働中に解決しない場合は、{support}でお知らせください。</p>"
            ),
        ),
        (
            "サポートはどこで受けられますか？",
            format!(
                "<p>公式の {support}（Discord）で受け付けています。このページで解決しない質問も、そちらでどうぞ。</p>"
            ),
        ),
        (
            "データの取り扱いについて知りたいです。",
            "<p>取得する情報とその扱いは <a href=\"/privacy\">プライバシーポリシー</a> に、\
利用条件は <a href=\"/terms\">利用規約</a> にまとめています。</p>"
                .to_string(),
        ),
    ];
    let mut body = format!(
        "<section class=\"faq-page\">{}\
<div class=\"page-heading\"><h1>よくある質問</h1>\
<p class=\"muted\">導入と使い方についての、よくある質問をまとめました。ここで解決しない場合はサポートサーバーへどうぞ。</p></div>",
        breadcrumbs_labels(&[("よくある質問", None)])
    );
    for (question, answer) in items {
        body.push_str(&format!(
            "<details><summary>{}</summary>{}</details>",
            esc(question),
            answer
        ));
    }
    body.push_str("</section>");
    render_page(
        &state,
        "/faq",
        &meta(
            "よくある質問",
            "AGOBOTの導入方法、料金、必要な権限、ダッシュボードでできること、困ったときの確認先をまとめた、よくある質問ページです。",
            "/faq",
        ),
        header_user(&state, &headers).as_ref(),
        &body,
    )
}

/// GET /features （原本: app/features/page.tsx）
pub async fn features_page(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let mut body = format!(
        "<section class=\"home-features\">{}\
<div class=\"page-heading\"><h1>機能紹介</h1></div>{}\
<p class=\"home-features-lead\">AGOBOT の機能は、下のコマンドに整理されています。<code>/quick</code> \
からは全機能を検索して直接実行できます。機能の追加や変更は、このページにも自動で反映されます。\
気になるジャンルはチップで絞り込めます。</p>",
        breadcrumbs_labels(&[("機能紹介", None)]),
        facts_strip(
            &[
                ("機能数", format!("全{TOTAL_FUNCTIONS}件")),
                ("コマンド", format!("{}つ＋/quick", COMMAND_GUIDES.len())),
                ("料金", "無料".to_string()),
                ("対象", "Discordサーバー".to_string()),
            ],
            "機能紹介の判断材料"
        )
    );
    // 原本 FeaturesExplorer（コマンド→ジャンル→機能の絞り込み explorere）は
    // クライアント部品。サーバー描画ではコマンド単位の紹介までを出す。
    for guide in COMMAND_GUIDES {
        body.push_str(&format!(
            "<section><h2><code>{}</code> {}</h2><p>{}</p>\
<p><a href=\"/commands/{}\">{} のガイドを見る →</a></p></section>",
            esc(guide.command),
            esc(guide.title),
            esc(guide.intro),
            guide.slug,
            esc(guide.command)
        ));
    }
    body.push_str("</section>");
    render_page(
        &state,
        "/features",
        &meta(
            "機能紹介",
            &format!("AGOBOTの機能は全部で{TOTAL_FUNCTIONS}件。コマンドごとに整理された全機能を、ジャンルごとに紹介します。"),
            "/features",
        ),
        header_user(&state, &headers).as_ref(),
        &body,
    )
}

/// GET /commands （原本: app/commands/page.tsx）
pub async fn commands_page(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let mut cards = String::new();
    for guide in COMMAND_GUIDES {
        cards.push_str(&format!(
            "<a href=\"/commands/{}\" class=\"command-card\"><div>\
<code class=\"command-code\">{}</code><h2>{}</h2></div>\
<span class=\"card-arrow\" aria-hidden=\"true\">→</span></a>",
            guide.slug,
            esc(guide.command),
            esc(guide.title)
        ));
    }
    let body = format!(
        "{}\
<div class=\"page-heading\"><h1>コマンド</h1></div>{}\
<p class=\"muted\" style=\"margin-bottom:20px\">各コマンドの詳しい使い方は、カード先のガイドで確認できます。Discord の中では\
<code>/quick</code> から全機能を検索して、そのまま実行することもできます。</p>\
<nav class=\"command-list\" aria-label=\"公開コマンド一覧\">{cards}</nav>",
        breadcrumbs_labels(&[("コマンド", None)]),
        facts_strip(
            &[
                ("コマンド数", format!("{}つ", COMMAND_GUIDES.len())),
                ("全機能数", format!("{TOTAL_FUNCTIONS}件")),
                ("使い方", "カードからガイドへ".to_string()),
                ("検索実行", "/quick".to_string()),
            ],
            "コマンドの判断材料"
        )
    );
    render_page(
        &state,
        "/commands",
        &meta(
            "コマンド",
            "AGOBOTのスラッシュコマンドと全機能の一覧。各コマンドの使い方ガイドへのリンク集です。",
            "/commands",
        ),
        header_user(&state, &headers).as_ref(),
        &body,
    )
}

/// GET /commands/{command} （原本: app/commands/[command]/page.tsx）
/// ジャンル一覧は生成データ由来のため、ここでは紹介文までを出す。
pub async fn command_page(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(command): Path<String>,
) -> Response {
    let user = header_user(&state, &headers);
    let Some(guide) = get_command_guide(&command) else {
        return render_not_found(&state, &format!("/commands/{command}"), user.as_ref());
    };
    let genres = command_genres(guide).unwrap_or_default();
    let function_count: usize = genres.iter().map(|g| g.functions.len()).sum();
    let guild_note = if guide.guild_only {
        "<p class=\"quiet-note\">このコマンドはサーバー内で使えます。</p>"
    } else {
        ""
    };
    let mut genre_cards = String::new();
    for genre in &genres {
        genre_cards.push_str(&format!(
            "<a href=\"/commands/{}/{}\" class=\"genre-card\"><div><h2>{}</h2><p>{}</p>\
<span class=\"detail-count\">{}件の機能を見る</span></div>\
<span class=\"card-arrow\" aria-hidden=\"true\">→</span></a>",
            esc(guide.slug),
            esc(&genre.slug),
            esc(&genre.title),
            esc(&genre.description),
            genre.functions.len(),
        ));
    }
    let body = format!(
        "{}\
<div class=\"page-heading compact-heading\"><code class=\"command-code\">{}</code>\
<h1>{}</h1><p class=\"muted\">{}</p>{guild_note}</div>{}\
<div class=\"genre-list\" aria-label=\"{}のジャンル\">{genre_cards}</div>",
        breadcrumbs_labels(&[
            ("コマンド", Some("/commands")),
            (&format!("{} {}", guide.command, guide.title), None),
        ]),
        esc(guide.command),
        esc(guide.title),
        esc(guide.description),
        facts_strip(
            &[
                ("ジャンル", format!("{}件", genres.len())),
                ("機能", format!("{function_count}件")),
                ("呼び出し方", guide.command.to_string()),
                (
                    "使える場所",
                    if guide.guild_only {
                        "サーバー内のみ".to_string()
                    } else {
                        "Discord内".to_string()
                    },
                ),
            ],
            &format!("{} の判断材料", guide.command)
        ),
        esc(guide.title),
    );
    render_page(
        &state,
        &format!("/commands/{}", guide.slug),
        &meta(
            &format!("{} {}", guide.command, guide.title),
            guide.description,
            &format!("/commands/{}", guide.slug),
        ),
        user.as_ref(),
        &body,
    )
}

/// GET /commands/{command}/{genre} （原本: app/commands/[command]/[genre]/page.tsx）
pub async fn genre_page(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((command, genre)): Path<(String, String)>,
) -> Response {
    let user = header_user(&state, &headers);
    let path = format!("/commands/{command}/{genre}");
    let Some(command_guide) = get_command_guide(&command) else {
        return render_not_found(&state, &path, user.as_ref());
    };
    let Some(genre_guide) = get_genre_guide(command_guide, &genre) else {
        return render_not_found(&state, &path, user.as_ref());
    };
    let mut cards = String::new();
    for feature in &genre_guide.functions {
        cards.push_str(&format!(
            "<article class=\"function-card\"><h2>{}</h2>",
            esc(&feature.title)
        ));
        if !feature.description.is_empty() {
            cards.push_str(&format!("<p>{}</p>", esc(&feature.description)));
        }
        if let Some(note) = &feature.note {
            if !note.is_empty() {
                cards.push_str(&format!("<p class=\"function-note\">{}</p>", esc(note)));
            }
        }
        cards.push_str("</article>");
    }
    let body = format!(
        "{}\
<div class=\"page-heading compact-heading\"><code class=\"command-code\">{}</code>\
<h1>{}</h1><p class=\"muted\">{}</p></div>{}\
<section class=\"function-list\" aria-label=\"{}の機能説明\">{cards}</section>\
<a class=\"back-link\" href=\"/commands/{}\">← {} のジャンル一覧へ戻る</a>",
        breadcrumbs_labels(&[
            ("コマンド", Some("/commands")),
            (
                command_guide.command,
                Some(&format!("/commands/{}", command_guide.slug))
            ),
            (&genre_guide.title, None),
        ]),
        esc(command_guide.command),
        esc(&genre_guide.title),
        esc(&genre_guide.description),
        facts_strip(
            &[
                ("機能", format!("{}件", genre_guide.functions.len())),
                ("呼び出し方", format!("{} から選択", command_guide.command)),
                (
                    "使える場所",
                    if command_guide.guild_only {
                        "サーバー内のみ".to_string()
                    } else {
                        "Discord内".to_string()
                    },
                ),
            ],
            &format!("{} の判断材料", genre_guide.title)
        ),
        esc(&genre_guide.title),
        esc(command_guide.slug),
        esc(command_guide.command),
    );
    render_page(
        &state,
        &path,
        &meta(
            &format!("{} | {}", genre_guide.title, command_guide.command),
            &genre_guide.description,
            &format!("/commands/{}/{}", command_guide.slug, genre_guide.slug),
        ),
        user.as_ref(),
        &body,
    )
}

/// GET /login （原本: app/login/page.tsx）
#[derive(Debug, Deserialize)]
pub struct LoginParams {
    error: Option<String>,
}

pub async fn login_page(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<LoginParams>,
) -> Response {
    if current_user(&state, &headers).is_some() {
        return redirect_to("/dashboard");
    }
    let button = if state.config.is_discord_configured() {
        "<a class=\"discord-login-button\" href=\"/api/auth/discord/authorize\">Discordでログイン</a>"
    } else {
        ""
    };
    let error = if params.error.is_some() {
        "<p class=\"login-error\" role=\"alert\">ログインできませんでした。</p>"
    } else {
        ""
    };
    let body = format!("<section class=\"login-page\"><h1>ログイン</h1>{button}{error}</section>");
    let mut page_meta = meta("ログイン | AGOBOT", "", "/login");
    page_meta.title_full = true;
    page_meta.noindex = true;
    render_page(
        &state,
        "/login",
        &page_meta,
        header_user(&state, &headers).as_ref(),
        &body,
    )
}

/// GET /jinrou/roles （原本: app/jinrou/roles/page.tsx）
pub async fn jinrou_roles_page(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let teams: [(&str, &str, &str); 3] = [
        ("village", "村人陣営", "人狼をすべて追放すれば勝ち。"),
        ("wolf", "人狼陣営", "人狼が村人と同じ数以上になれば勝ち。"),
        (
            "third",
            "第三者陣営",
            "どちらの陣営とも違う、自分だけの勝ち方をねらいます。",
        ),
    ];
    let mut body = format!(
        "{}\
<section class=\"hero\"><img src=\"/img/jinrou/jinrou.png\" alt=\"人狼\" /><div>\
<h1>人狼 役職図鑑</h1>\
<p class=\"muted\" style=\"margin:0\">AGOBOT の人狼に出てくる {} の役職です。<code>/game</code> から人狼を選んで遊べます。\
役職を押すと、くわしい説明が見られます。</p></div></section>",
        breadcrumbs_labels(&[("人狼 役職図鑑", None)]),
        JINROU_ROLES.len()
    );
    for (team, label, note) in teams {
        let roles: Vec<_> = JINROU_ROLES.iter().filter(|r| r.team == team).collect();
        body.push_str(&format!(
            "<section><h2>{}（{}）</h2><p class=\"muted\">{}</p><div class=\"grid\">",
            label,
            roles.len(),
            note
        ));
        for role in roles {
            let image = role.image.unwrap_or("/img/nomal.png");
            let alt = if role.image.is_some() { role.name } else { "" };
            body.push_str(&format!(
                "<a href=\"/jinrou/roles/{}\" class=\"card game-card\">\
<img src=\"{}\" alt=\"{}\" /><div><strong>{}</strong>\
<div class=\"muted\">{}</div></div></a>",
                esc(role.id),
                esc(image),
                esc(alt),
                esc(role.name),
                esc(role.ability)
            ));
        }
        body.push_str("</div></section>");
    }
    render_page(
        &state,
        "/jinrou/roles",
        &meta(
            "人狼 役職図鑑",
            "AGOBOTの人狼ゲームに登場する全役職の図鑑。各役職の陣営と能力を解説します。",
            "/jinrou/roles",
        ),
        header_user(&state, &headers).as_ref(),
        &body,
    )
}

/// GET /jinrou/roles/{id} （原本: app/jinrou/roles/[id]/page.tsx）
pub async fn jinrou_role_page(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let user = header_user(&state, &headers);
    let decoded = percent_decode(&id);
    let role = find_role(&id).or_else(|| find_role(&decoded));
    let Some(role) = role else {
        return render_not_found(&state, &format!("/jinrou/roles/{id}"), user.as_ref());
    };
    let image = role.image.unwrap_or("/img/nomal.png");
    let alt = if role.image.is_some() { role.name } else { "" };
    let no_image_note = if role.image.is_none() {
        "<p class=\"muted\" style=\"margin:0\">この役職の絵はまだありません。</p>"
    } else {
        ""
    };
    let body = format!(
        "{}\
<section class=\"hero\"><img src=\"{}\" alt=\"{}\" /><div>\
<span class=\"badge\">{}</span><h1>{}</h1>{no_image_note}</div></section>\
<div class=\"grid\">\
<div class=\"card\"><strong>陣営</strong><div class=\"muted\">{}</div></div>\
<div class=\"card\"><strong>能力</strong><div class=\"muted\">{}</div></div>\
<div class=\"card\"><strong>勝ち方</strong><div class=\"muted\">{}</div></div></div>",
        breadcrumbs_labels(&[("人狼 役職図鑑", Some("/jinrou/roles")), (role.name, None)]),
        esc(image),
        esc(alt),
        esc(role.team_label),
        esc(role.name),
        esc(role.team_label),
        esc(role.ability),
        esc(role.win)
    );
    render_page(
        &state,
        &format!("/jinrou/roles/{}", role.id),
        &meta(
            &format!("{} | 人狼 役職図鑑", role.name),
            &format!("{}（{}）：{}", role.name, role.team_label, role.ability),
            &format!("/jinrou/roles/{}", role.id),
        ),
        user.as_ref(),
        &body,
    )
}

/// 簡易パーセントデコード（原本 findRole の decodeURIComponent 相当）。
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = |b: u8| -> Option<u8> {
                match b {
                    b'0'..=b'9' => Some(b - b'0'),
                    b'a'..=b'f' => Some(b - b'a' + 10),
                    b'A'..=b'F' => Some(b - b'A' + 10),
                    _ => None,
                }
            };
            if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ---------------------------------------------------------------- クレジット

/// 原本: lib/voicevox-credits.ts の VOICEVOX_CHARACTERS（機械抽出ではなく写し）。
const VOICEVOX_CHARACTERS: &[(&str, &[&str])] = &[
    (
        "四国めたん",
        &[
            "あまあま",
            "ノーマル",
            "セクシー",
            "ツンツン",
            "ささやき",
            "ヒソヒソ",
        ],
    ),
    (
        "ずんだもん",
        &[
            "あまあま",
            "ノーマル",
            "セクシー",
            "ツンツン",
            "ささやき",
            "ヒソヒソ",
            "ヘロヘロ",
            "なみだめ",
        ],
    ),
    ("春日部つむぎ", &["ノーマル"]),
    ("波音リツ", &["ノーマル", "クイーン"]),
    ("雨晴はう", &["ノーマル"]),
    ("玄野武宏", &["ノーマル", "喜び", "ツンギレ", "悲しみ"]),
    (
        "白上虎太郎",
        &["ふつう", "わーい", "びくびく", "おこ", "びえーん"],
    ),
    (
        "青山龍星",
        &[
            "ノーマル",
            "熱血",
            "不機嫌",
            "喜び",
            "しっとり",
            "かなしみ",
            "囁き",
        ],
    ),
    ("冥鳴ひまり", &["ノーマル"]),
    (
        "九州そら",
        &["あまあま", "ノーマル", "セクシー", "ツンツン", "ささやき"],
    ),
    (
        "もち子(cv明日葉よもぎ)",
        &[
            "ノーマル",
            "セクシー／あん子",
            "泣き",
            "怒り",
            "喜び",
            "のんびり",
        ],
    ),
    ("剣崎雌雄", &["ノーマル"]),
    (
        "WhiteCUL",
        &["ノーマル", "たのしい", "かなしい", "びえーん"],
    ),
    (
        "後鬼",
        &["人間ver.", "ぬいぐるみver.", "人間（怒り）ver.", "鬼ver."],
    ),
    ("No.7", &["ノーマル", "アナウンス", "読み聞かせ"]),
    ("ちび式じい", &["ノーマル"]),
    ("櫻歌ミコ", &["ノーマル", "第二形態", "ロリ"]),
    ("小夜/SAYO", &["ノーマル"]),
    (
        "ナースロボ＿タイプT",
        &["ノーマル", "楽々", "恐怖", "内緒話"],
    ),
    ("†聖騎士紅桜†", &["ノーマル"]),
    ("雀松朱司", &["ノーマル"]),
    ("麒ヶ島宗麟", &["ノーマル"]),
    ("春歌ナナ", &["ノーマル"]),
    (
        "猫使アル",
        &["ノーマル", "おちつき", "うきうき", "つよつよ", "へろへろ"],
    ),
    (
        "猫使ビィ",
        &["ノーマル", "おちつき", "人見知り", "つよつよ"],
    ),
    (
        "中国うさぎ",
        &["ノーマル", "おどろき", "こわがり", "へろへろ"],
    ),
    ("栗田まろん", &["ノーマル"]),
    ("あいえるたん", &["ノーマル"]),
    (
        "満別花丸",
        &["ノーマル", "元気", "ささやき", "ぶりっ子", "ボーイ"],
    ),
    ("琴詠ニア", &["ノーマル"]),
    ("Voidoll(CV:丹下桜)", &["ノーマル"]),
    ("ぞん子", &["ノーマル", "低血圧", "覚醒", "実況風"]),
    (
        "中部つるぎ",
        &["ノーマル", "怒り", "ヒソヒソ", "おどおど", "絶望と敗北"],
    ),
    ("離途", &["ノーマル", "シリアス"]),
    ("黒沢冽白", &["ノーマル"]),
    (
        "ユーレイちゃん(CV:神崎零)",
        &["ノーマル", "甘々", "哀しみ", "ささやき", "ツクモちゃん"],
    ),
    ("東北ずん子", &["ノーマル"]),
    ("東北きりたん", &["ノーマル"]),
    ("東北イタコ", &["ノーマル"]),
    (
        "あんこもん",
        &["ノーマル", "つよつよ", "よわよわ", "けだるげ", "ささやき"],
    ),
];

const VOICEVOX_CREDITS_AS_OF: &str = "2026年11月8日";
const FONT_LICENSES_URL: &str = "https://github.com/deshihito/BOT/tree/main/assets/fonts/licenses";
const OFL: &str = "SIL Open Font License 1.1";
const OFL_URL: &str = "https://openfontlicense.org";

/// 原本: lib/font-credits.ts の FONT_CREDITS。
const FONT_CREDITS: &[(&str, &str, Option<&str>)] = &[
    ("Bruno Ace SC", OFL, Some(OFL_URL)),
    ("Castoro Titling", OFL, Some(OFL_URL)),
    ("Dancing Script", OFL, Some(OFL_URL)),
    ("Dela Gothic One", OFL, Some(OFL_URL)),
    ("Dot Gothic 16", OFL, Some(OFL_URL)),
    ("Exo 2", OFL, Some(OFL_URL)),
    ("Hachi Maru Pop", OFL, Some(OFL_URL)),
    ("Inconsolata", OFL, Some(OFL_URL)),
    ("M PLUS Rounded 1c", OFL, Some(OFL_URL)),
    ("Noto Color Emoji", OFL, Some(OFL_URL)),
    ("Poltawski Nowy", OFL, Some(OFL_URL)),
    ("Rampart One", OFL, Some(OFL_URL)),
    ("Reggae One", OFL, Some(OFL_URL)),
    ("RocknRoll One", OFL, Some(OFL_URL)),
    ("Vina Sans", OFL, Some(OFL_URL)),
    ("Yuji Syuku", OFL, Some(OFL_URL)),
    ("Yusei Magic", OFL, Some(OFL_URL)),
    ("Zen Old Mincho", OFL, Some(OFL_URL)),
    (
        "JiyunoTsubasa（自由の翼フォント）",
        "旧 M+ FONT LICENSE 準拠（© たぬき侍／たぬきフォント）",
        Some("https://tanukifont.com/jiyu-no-tsubasa/"),
    ),
];

/// 原本: lib/audio-credits.ts の AUDIO_DATA_CREDITS。
const AUDIO_DATA_CREDITS: &[(&str, &str, &str, &str, &str)] = &[
    (
        "HRTF（頭部伝達関数）",
        "KEMAR HRTF Measurements",
        "Bill Gardner and Keith Martin, MIT Media Lab (Copyright 1994 by the MIT Media Laboratory)",
        "著者の引用を条件に、無制限に利用できます。",
        "https://sound.media.mit.edu/resources/KEMAR.html",
    ),
    (
        "スピーカー特性・指向性",
        "DirPat — Database and Viewer of 2D/3D Directivity Patterns of Sound Sources and Receivers",
        "M. Brandner, M. Frank, and D. Rudrich, IEM, University of Music and Performing Arts Graz (AES Convention 144, 2018)",
        "CC0（パブリックドメイン）。Neumann KH120A / Tannoy System 1200 / Yamaha DXR8 / Genelec 8020 の実測データを使用。",
        "https://phaidra.kug.ac.at/detail/o:68229",
    ),
];

/// GET /credits （原本: app/credits/page.tsx）
pub async fn credits_page(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let style_count: usize = VOICEVOX_CHARACTERS.iter().map(|(_, s)| s.len()).sum();
    let mut characters = String::new();
    for (name, styles) in VOICEVOX_CHARACTERS {
        characters.push_str(&format!(
            "<li><strong>VOICEVOX:{}</strong><br /><span class=\"muted\">スタイル：{}</span></li>",
            esc(name),
            esc(&styles.join("、"))
        ));
    }
    let mut fonts = String::new();
    for (name, license, url) in FONT_CREDITS {
        let license_html = match url {
            Some(url) => format!(
                "<a href=\"{}\" target=\"_blank\" rel=\"noreferrer\">{}</a>",
                esc(url),
                esc(license)
            ),
            None => esc(license),
        };
        fonts.push_str(&format!(
            "<li><strong>{}</strong><br /><span class=\"muted\">{}</span></li>",
            esc(name),
            license_html
        ));
    }
    let mut audio = String::new();
    for (usage, name, credit, terms, url) in AUDIO_DATA_CREDITS {
        audio.push_str(&format!(
            "<li><strong>{}：{}</strong><br /><span class=\"muted\">{}</span><br />\
<span class=\"muted\">{} <a href=\"{}\" target=\"_blank\" rel=\"noreferrer\">出典</a></span></li>",
            esc(usage),
            esc(name),
            esc(credit),
            esc(terms),
            esc(url)
        ));
    }
    let body = format!(
        "<article class=\"legal-page\">{}\
<h1>クレジット</h1>\
<p>AGOBOTの読み上げ機能は、音声合成ソフトウェア<strong>VOICEVOX</strong>のキャラクターボイスを使用しています。\
使用している全キャラクターのクレジットと、使用フォント・立体音響の実測データの出典を以下に表記します。</p>\
<h2>音声合成</h2><ul>\
<li>ソフトウェア：<a href=\"https://voicevox.hiroshiba.jp/\" target=\"_blank\" rel=\"noreferrer\">VOICEVOX</a></li>\
<li>音声合成API：<a href=\"https://tts.quest/\" target=\"_blank\" rel=\"noreferrer\">VOICEVOX Web API（api.tts.quest）</a>を利用しています。</li></ul>\
<h2>キャラクタークレジット</h2>\
<p>読み上げで利用できる全{}キャラクター（全{}スタイル）のクレジットです。\
一覧は{}時点のものです。各キャラクターの利用条件は、それぞれの利用規約に従います。</p>\
<ul>{characters}</ul>\
<p class=\"muted\">VOICEVOX はヒホ（Hiroshiba）氏による音声合成ソフトウェアです。キャラクターごとに権利者と利用規約が異なります。</p>\
<h2>フォント</h2>\
<p>引用画像（MIQ）やレベルアップカード、将棋の駒字などの画像生成では、以下のフォントを使用しています。\
各フォントの著作権表示とライセンス全文は、リポジトリの\
<a href=\"{}\" target=\"_blank\" rel=\"noreferrer\">assets/fonts/licenses/</a>に同梱しています。</p>\
<ul>{fonts}</ul>\
<p class=\"muted\">リポジトリ直下の font.ttf は Hachi Maru Pop です。</p>\
<h2>音響データ（立体音響）</h2>\
<p>立体音響では、HRTF・スピーカー特性に以下の実測データを使用しています（残響は FDN で合成しています）。</p>\
<ul>{audio}</ul></article>",
        breadcrumbs_labels(&[("クレジット", None)]),
        VOICEVOX_CHARACTERS.len(),
        style_count,
        VOICEVOX_CREDITS_AS_OF,
        FONT_LICENSES_URL
    );
    render_page(
        &state,
        "/credits",
        &meta(
            "クレジット",
            "AGOBOTの読み上げ機能で使用しているVOICEVOXのキャラクター、使用フォント、立体音響の実測データのクレジット一覧です。",
            "/credits",
        ),
        header_user(&state, &headers).as_ref(),
        &body,
    )
}

/// GET /terms （原本: app/terms/page.tsx）
pub async fn terms_page(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let body = format!(
        "<article class=\"legal-page\">{}\
<h1>利用規約</h1>\
<p class=\"draft-note\"><strong>利用規約</strong><br />運営者名、問い合わせ先、準拠法・管轄について。</p>\
<p>この利用規約（以下「本規約」）は、<strong>[Luna]</strong>（以下「運営者」）が提供するDiscord Bot「AGOBOT」および関連サポートウェブサイト（以下あわせて「本サービス」）の利用条件を定めるものです。利用者は、本サービスを利用することで本規約に同意したものとします。</p>\
<h2>1. 本サービス</h2>\
<p>本サービスには、Discord上のコマンド、ゲーム、音楽再生、ボイス関連機能、コイン機能、関連するウェブページ等が含まれます。機能の内容や提供範囲は、予告なく追加・変更されることがあります。</p>\
<h2>2. 利用条件</h2>\
<p>利用者は、Discordの利用規約およびガイドライン、本規約ならびに適用される法令を守って本サービスを利用してください。サーバー管理者は、Botに必要な権限を付与し、利用する機能についてサーバー参加者へ必要な説明を行ってください。</p>\
<h2>3. 禁止事項</h2><ul>\
<li>法令または公序良俗に反する行為、第三者の権利・利益を侵害する行為</li>\
<li>本サービスやDiscord、外部サービスの運営を妨害し、過度な負荷を与える行為</li>\
<li>不正アクセス、脆弱性の悪用、Botの解析・改変など運営者の許可のない行為</li>\
<li>権利や必要な同意を得ていない音声、文章、画像その他のデータを送信・利用する行為</li>\
<li>運営者が不適切と判断するその他の行為</li></ul>\
<h2>4. ユーザーコンテンツと外部サービス</h2>\
<p>利用者は、自ら送信・入力する文章、ファイル、リンク等について必要な権利・許諾を有することを確認するものとします。Discord、音楽配信・動画サービス、AI・音声処理サービス、ホスティング等の外部サービスを利用する機能には、それぞれの利用規約・ポリシーが適用されます。特に、AIチャットでDeepAIを、VC文字起こしでSarashinaを利用する場合、各サービスへ入力文章や音声データが送信されます。利用者は<a href=\"https://deepai.org/privacy-policy\" target=\"_blank\" rel=\"noreferrer\">DeepAIのプライバシーポリシー</a>その他各サービスが定める条件に準じて利用するものとします。各サービスではリクエスト、プロンプト、音声、生成結果およびメタデータが記録される場合があるため、秘密情報や第三者の個人情報等を送信しないでください。外部サービスの障害、仕様変更、提供停止等により本サービスの一部が利用できない場合があります。</p>\
<h2>5. 提供の中断・変更・停止</h2>\
<p>運営者は、保守、障害、セキュリティ上の必要、外部サービスの状況その他の理由により、本サービスの全部または一部を中断、変更または終了することがあります。利用者が本規約に違反した場合、または運営上必要と判断した場合、利用を制限することがあります。</p>\
<h2>6. 免責</h2>\
<p>運営者は、本サービスが常に中断なく利用できること、特定の目的に適合すること、情報が正確・完全であることを保証しません。運営者の故意または重過失による場合、その他法令上免責が認められない場合を除き、本サービスに関連して利用者に生じた損害について責任を負いません。本項は適用法令により認められる範囲で適用されます。</p>\
<h2>7. 規約の変更</h2>\
<p>運営者は、必要に応じて本規約を変更できます。変更後の規約は、本ページに掲載した時点またはページに記載する発効日から効力を生じます。</p>\
<h2>8. 準拠法・管轄</h2>\
<p>本規約に関する準拠法および合意管轄裁はLunaおよびdeshihitoが所属している企業と関連はございません。<strong>[lunamOOn]</strong>とします。</p>\
<h2>9. お問い合わせ</h2>\
<p>本規約に関するお問い合わせ先：<strong>[deshihito79@gmail.com]</strong></p>\
<h2>10. サービス内通貨等</h2>\
<p>本サービス内で利用できるコイン、トークンその他のサービス内通貨・ポイントは、本サービス内でのみ利用できるものであり、金銭的価値を有しません。利用者は、これらを現金、暗号資産その他の金銭的価値を有するものへ交換すること、払い戻しを受けること、または運営者が別途認める場合を除き第三者へ譲渡することはできません。</p>\
<p class=\"muted\">制定日：[2026:10:16] ／ 最終更新日：[2026:10:16]</p></article>",
        breadcrumbs_labels(&[("利用規約", None)])
    );
    render_page(
        &state,
        "/terms",
        &meta(
            "利用規約",
            "AGOBOTの利用規約です。ご利用の前にご確認ください。",
            "/terms",
        ),
        header_user(&state, &headers).as_ref(),
        &body,
    )
}

/// GET /privacy （原本: app/privacy/page.tsx）
pub async fn privacy_page(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let body = format!(
        "<article class=\"legal-page\">{}\
<h1>プライバシーポリシー</h1>\
<p class=\"draft-note\"><strong>プライバシーポリシー</strong><br />運営者の正式名称、問い合わせ先、保存期間、外部サービスについて。</p>\
<p><strong>Luna</strong>（以下「運営者」）は、Discord Bot「AGOBOT」と関連ウェブサイト（以下「本サービス」）における利用者に関する情報を、以下のとおり取り扱います。</p>\
<h2>1. 取得する情報</h2><ul>\
<li>DiscordのユーザーID、サーバーID、チャンネルID、表示名など、機能の提供に必要な識別情報</li>\
<li>コマンドの入力、設定、ゲームの進行・結果・ランキング、コイン残高・取引履歴など、利用者が機能を使う際に生じる情報</li>\
<li>音楽機能で利用者が指定する検索語、リンク、プレイリスト等</li>\
<li>音声機能を利用者が開始した場合に処理される音声および文字起こし結果など、当該機能の提供に必要な情報</li>\
<li>不具合対応・セキュリティ確保のためのエラーログ、実行記録等</li>\
<li>本ウェブサイトの運営に伴い、ホスティング事業者が記録するアクセスログ等</li></ul>\
<h2>2. 利用目的</h2><ul>\
<li>コマンドへの応答、ゲーム・音楽・ボイス機能など本サービスの提供</li>\
<li>設定、プレイリスト、残高、ランキング等の保存と復元</li>\
<li>不具合の調査、問い合わせへの対応、不正利用・障害の防止</li>\
<li>本サービスの保守、改善、重要なお知らせの提供</li>\
<li>法令上必要な対応</li></ul>\
<h2>3. 音声機能について</h2>\
<p>文字起こしなどの音声機能は、利用者が機能を開始したときに対象のボイスチャンネルの音声を処理し、結果を設定されたテキストチャンネルへ送信する場合があります。利用前に、参加者へ音声処理と結果の送信について周知し、必要な同意を得てください。録音データは、文字起こし等の処理のために一時的に処理されるものであり、当方のデータベースには保存しません。文字起こし結果は、サーバー管理者が設定したDiscord内のテキストチャンネルに投稿されます（投稿された内容の保持はDiscordの仕様によります）。音声処理には外部のAIサービス（Sarashina）を利用し、処理に必要な音声データが同サービスへ送信されます。</p>\
<h2>4. 外部サービスへの提供・委託</h2>\
<p>当方は、本サービスの提供にあたり、主に次の外部サービスを利用します。機能によっては、利用者が入力した文章、検索語、音声データ、識別情報等が、機能の提供に必要な範囲で各サービスに送信されます。</p><ul>\
<li>Discord（プラットフォーム。メッセージ、音声、ユーザー情報の処理）</li>\
<li>Supabase（データベース。ユーザーID、サーバーID、設定、ゲーム進行、残高、生存確認の活動記録等を保存）</li>\
<li>DeepAI（AIサービス。利用者がAIチャット等の機能を起動した場合に、入力された文章や会話の文脈等が推論処理のために送信されます）</li>\
<li>Sarashina（AIサービス。VC文字起こし等の音声機能を起動した場合に、音声データ等が処理のために送信されます）</li>\
<li>Vercel（本ウェブサイトのホスティング。アクセスログが記録される場合があります）</li>\
<li>音楽／動画サービス（YouTube等。利用者が指定した検索語やリンクが送信されます）</li></ul>\
<p>各サービスにおける情報の取扱いについては、各事業者のプライバシーポリシーをご確認ください。</p>\
<h2>5. 保存期間と削除</h2>\
<p>保存する情報と保存期間の目安は次のとおりです。サーバーの設定、ゲームの進行、コイン残高・取引履歴、生存確認の登録・活動記録は、本サービスの提供に必要な期間（法令上保存が必要な期間を含みます）保存します。不要となった情報は、削除または個人を識別できない形にします。利用者が生存確認の登録を解除した場合、登録情報と活動記録は削除され、それ以降の記録は行いません。利用者ご本人またはサーバー管理者は、運営者への連絡により、ご自身に関する情報や当該サーバーに関する設定情報などの削除を依頼できます。サーバーから本Botが削除された場合の設定情報についても、同様に削除依頼の対象となります。削除依頼の窓口は deshihito79@gmail.com です（サポートサーバー https://discord.gg/dCAQzJUaa9 からも受け付けます）。本人確認のうえ、合理的な期間内に対応します。</p>\
<h2>6. 安全管理</h2>\
<p>運営者は、情報への不正アクセス、漏えい、紛失、改ざん等を防ぐため、合理的な安全管理措置を講じます。情報を取り扱う委託先がある場合は、委託先の選定および必要な監督を行います。</p>\
<h2>7. 利用者からの請求</h2>\
<p>利用者は、法令に基づき、自身に関する情報の開示、訂正、利用停止、削除等を求めることができます。本人確認のうえ、下記窓口で受け付けます。具体的な手続きは、第5条（保存期間と削除）に定めるとおりです。</p>\
<h2>8. Cookie等・広告について</h2>\
<p>本ウェブサイトのアプリケーションは、現時点では独自の広告Cookieやアクセス解析機能を設けていません。ホスティング事業者の標準ログや、将来追加する外部機能に伴う情報取得については、導入状況を確認して必要に応じて更新します。</p>\
<p>本ウェブサイトでは、今後、第三者が提供する広告サービス（Google AdSense等）を利用する場合があります。その場合、当該第三者事業者は、利用者の興味に応じたパーソナライズ広告を配信するため、Cookieを使用して本ウェブサイトや他のウェブサイトへの過去のアクセス情報等を取得することがあります。パーソナライズ広告は、Googleの広告設定（https://adssettings.google.com/）から無効化できます。Cookieの使用全般については、ブラウザの設定により無効化することもできます（その場合、本ウェブサイトの一部機能が利用できないことがあります）。広告サービスを導入する際は、利用する事業者名等を本条に追記します。</p>\
<h2>9. 改定</h2>\
<p>本ポリシーは、法令やサービス内容の変更に応じて改定することがあります。重要な変更は、本ページまたは本サービス上でお知らせします。</p>\
<h2>10. 運営者・お問い合わせ</h2>\
<p>運営者：Luna</p><p>問い合わせ先：deshihito79@gmail.com</p>\
<p class=\"muted\">制定日：2026年10月19日 ／ 最終更新日：2026年11月7日（第8条に広告配信に関する記載を追加）</p></article>",
        breadcrumbs_labels(&[("プライバシーポリシー", None)])
    );
    render_page(
        &state,
        "/privacy",
        &meta(
            "プライバシーポリシー",
            "AGOBOTのプライバシーポリシー。取得する情報とその利用目的について説明します。",
            "/privacy",
        ),
        header_user(&state, &headers).as_ref(),
        &body,
    )
}

/// GET /intents （原本: app/intents/page.tsx。文面は英語のまま写す）
pub async fn intents_page(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let body = INTENTS_BODY;
    let mut page_meta = PageMeta {
        title: Some("Privileged Gateway Intents — Use Cases | AGOBOT".to_string()),
        title_full: true,
        ..Default::default()
    };
    page_meta.canonical = Some("/intents".to_string());
    render_page(
        &state,
        "/intents",
        &page_meta,
        header_user(&state, &headers).as_ref(),
        body,
    )
}

const INTENTS_BODY: &str = r##"<article class="legal-page">
<h1>Privileged Gateway Intents — Use Cases</h1>
<p>This page provides use-case evidence for the privileged gateway intent request of the Discord application <strong>AGO BOT</strong> (Application ID: 1476636487784337428). AGO BOT is a multi-purpose Discord bot in production use in its support server and many other servers. How the bot collects, uses, and retains data is described in our <a href="/privacy">Privacy Policy</a>. Each section below shows one requested intent, screenshots of the feature working in a live server, and why the feature cannot work without that intent.</p>
<h2>1. Server Members Intent</h2>
<p>The screenshots below show the Server Assist settings of the <code>/support</code> panel (top, middle, and bottom of the feature list). The following admin-configured features run on member join and leave events, and therefore require the Server Members Intent:</p>
<ul>
<li><strong>Join / leave messages</strong> — announce a member joining or leaving to a channel chosen by the server admins.</li>
<li><strong>Auto-role</strong> — automatically grant a configured role when a member joins.</li>
<li><strong>Server log</strong> — record joins, leaves, message deletions, and role / channel changes for the server admins.</li>
<li><strong>Invite tracker</strong> — record which invite link each new member used to join.</li>
<li><strong>Role restore (sticky roles)</strong> — save the roles of a member who leaves and restore them when the same user rejoins.</li>
</ul>
<img src="/img/intents/members-1.jpg" alt="Server Assist settings list, part 1: join/leave messages and auto-role on member join" style="width:100%;height:auto" />
<img src="/img/intents/members-2.jpg" alt="Server Assist settings list, part 2: AutoMod, polls, server log and invite tracker" style="width:100%;height:auto" />
<img src="/img/intents/members-3.jpg" alt="Server Assist settings list, part 3: role restore (sticky roles) and custom replies" style="width:100%;height:auto" />
<p>Without this intent, member join / leave events are not delivered and the member cache is incomplete, so none of the features above can operate. Discord provides no alternative event source for joins and leaves.</p>
<h2>2. Presence Intent</h2>
<p>The screenshot below shows the &quot;activity frequency&quot; view of the survival check feature (<code>/fujo</code>), a welfare-check feature. It displays how often a registered user was detected as active (83 times in the last 24 hours, 373 times in the last 7 days, 635 times in the last 30 days), with the footer &quot;Survival Surveillance System&quot; and a note that detections are counted at most once every 5 minutes.</p>
<img src="/img/intents/presence.jpg" alt="Survival check activity frequency panel showing detection counts for the last 24 hours, 7 days and 30 days" style="width:100%;height:auto" />
<p>This feature is opt-in only: it tracks solely users who explicitly registered for it, and they can unregister at any time. It detects signs of activity from three signals — sending a message, joining a voice channel, and presence status changes. If a registered user shows no activity for a period they configure themselves, the bot posts a message the user wrote in advance to a channel they chose, so their community can check on them. Many users are regularly online without ever sending messages or joining voice channels; for those users, a presence status change is the only detectable sign of life. Without the Presence Intent, the feature would falsely report active-but-silent users as missing, so its purpose cannot be achieved without this intent. Only the status value (for example &quot;online&quot;) and a timestamp are stored — never activities, game titles, or custom status text.</p>
<h2>3. Message Content Intent</h2>
<p>This re-application is limited to use cases in which the message author never invokes our bot: the message was posted by a different bot, an admin pre-configured a rule that must act on ordinary conversation, or the ordinary conversation itself is the input or the payload. Our legacy text (prefix) commands are <strong>not</strong> part of this request — 181 of the 183 actions in our action registry are already reachable through application commands — and neither are the parts of our moderation that duplicate Discord&apos;s built-in AutoMod (invite-link, external-link and mention-spam checks). The five screenshots in this section were captured on 2026-11-10 in a live server where the bot operates.</p>
<h3>Image 1 — Detection of other bots&apos; bump / up success messages</h3>
<p>Server-listing bots such as DISBOARD and Dissoku post a success message when a server is bumped. Those bots never mention our bot, and bots cannot invoke each other&apos;s application commands. Our bot reads the success embed, starts that server&apos;s bump cooldown timer, schedules the reminder notification, and records the result in an RTA (speedrun) leaderboard. Without this intent, another bot&apos;s message that does not mention ours is delivered with its embed empty, so this detection is impossible.</p>
<figure><img src="/img/intents/message-bump.jpg" alt="The bot detecting another listing bot's bump/up success message and posting an RTA record" style="width:100%;height:auto" /><figcaption>Image 1 — Bump / up detection: another listing bot&apos;s success message is detected, and the cooldown timer and RTA record are started.</figcaption></figure>
<h3>Image 2 — Cross-server global chat relay, gated by a pre-relay filter</h3>
<p>Channels that server admins register are linked across servers, and ordinary messages posted in one server are relayed to the linked channels in other servers under the author&apos;s name and avatar — the message text itself is the payload, so there is no invocation step a slash command could replace. Before any message is relayed, it is checked against blocked-word lists, including each destination server&apos;s own list applied to a message it did not originate. Discord&apos;s built-in AutoMod acts only inside the server where a message was posted; it cannot apply a different server&apos;s word list, and it cannot decide whether a message may leave its server.</p>
<figure><img src="/img/intents/message-globalchat.jpg" alt="Global chat: relayed conversation, a message stopped by the pre-relay filter, and the destination channel where it never arrived" style="width:100%;height:auto" /><figcaption>Image 2 — Cross-server global chat: (top) relayed conversation flowing between servers; (middle) a message stopped by the pre-relay filter, marked as blocked; (bottom) the destination server&apos;s global-chat channel, where the stopped message never arrived.</figcaption></figure>
<h3>Image 3 — Opt-in auto-translation of a user&apos;s own messages</h3>
<p>A user who has explicitly opted in (the setting is off by default, and the user chooses the source and target languages) simply speaks in their own language: each of their ordinary messages is translated, the original is deleted, and the translation is reposted via a channel webhook under the user&apos;s own name and avatar. A message context menu command translates a single message that a reader selects after the fact; it cannot replace the speaker&apos;s own messages in the flow of a live conversation. Translation runs on our self-hosted LibreTranslate instance, so the text is not sent to any third-party translation service.</p>
<figure><img src="/img/intents/message-translation.jpg" alt="Auto-translation settings switched ON (Japanese to English) and a message reposted in English under the user's own name and avatar" style="width:100%;height:auto" /><figcaption>Image 3 — Opt-in auto-translation: the setting switched ON (Japanese → English), and the user&apos;s message reposted in English under their own name and avatar.</figcaption></figure>
<h3>Image 4 — Admin moderation logs: deleted / edited messages and cross-channel flood detection</h3>
<p>The content of a deleted message exists for our bot only in the copy delivered when the message was originally posted: once a message is deleted, no command or API call can retrieve its text after the fact. Where server admins enable this feature, the bot posts the text of deleted messages and the before / after text of edited messages to an admin-only log channel. The same log channel also receives the moderation detections that compare messages across time, channels and users — checks the AutoMod API has no trigger for, such as cross-channel flooding: the same user posting the same text in multiple channels within 60 seconds.</p>
<figure><img src="/img/intents/message-modlog.jpg" alt="AutoMod settings with cross-channel flood detection enabled, and deleted / edited message records in the admin log channel" style="width:100%;height:auto" /><figcaption>Image 4 — Admin moderation logs: (top) AutoMod settings showing the cross-channel flood detection (same text 3 times within 60 seconds across multiple channels); (below) deleted message content and before / after edit records in the admin log channel.</figcaption></figure>
<h3>Image 5 — Resident (always-on) shiritori in admin-designated channels</h3>
<p>In up to five channels per server that an admin designates, our word-chain game runs continuously: there is no game session and no start action, so every ordinary message in the channel is a potential move. A message consisting of a kana word is treated as a move and checked against the current chain; ordinary chat that is not a kana word is silently ignored. The bot must therefore read the content of every message in those channels simply to tell moves from chat; it tracks the chain in the background and posts a notice only when a chain breaks, showing the chain length reached and the channel&apos;s record.</p>
<figure><img src="/img/intents/message-shiritori.jpg" alt="Resident shiritori: kana messages continuing the chain in a designated channel and a break notice showing the chain length and record" style="width:100%;height:auto" /><figcaption>Image 5 — Resident shiritori: kana messages continue the chain in an admin-designated channel; a break notice shows the chain length reached and the channel record.</figcaption></figure>
<p>Two further use cases are described in our application without screenshots: an NG-word game in which a participant is eliminated for using an assigned secret word in natural conversation, and admin-defined keyword automation, where a phrase appearing anywhere in an ordinary message triggers a combined reply, reaction and / or role grant that AutoMod&apos;s block / alert / timeout actions cannot perform. Message content is processed in memory only and is never stored as raw text in our external database; it is sent to a third party only when a user explicitly invokes an AI feature.</p>
<p class="muted">Screenshots captured on 2026-11-05 in a live server where the bot operates. In the screenshots the bot appears as &quot;5分で死ぬbot&quot;, which is AGO BOT&apos;s in-server nickname.</p>
</article>"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_decode_handles_utf8_and_plain() {
        assert_eq!(percent_decode("villager"), "villager");
        assert_eq!(percent_decode("%E3%81%82"), "あ");
        assert_eq!(percent_decode("100%"), "100%");
    }

    #[test]
    fn jinrou_roles_data_loaded() {
        assert_eq!(JINROU_ROLES.len(), 30);
        let seer = find_role("seer").unwrap();
        assert_eq!(seer.name, "占い師");
        assert_eq!(seer.team, "village");
    }

    #[test]
    fn voicevox_counts() {
        let styles: usize = VOICEVOX_CHARACTERS.iter().map(|(_, s)| s.len()).sum();
        assert_eq!(VOICEVOX_CHARACTERS.len(), 40);
        assert!(styles > 80);
    }
}
