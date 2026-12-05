//! コマンド解説（/commands）のサイト側メタ情報。
//!
//! 原本: deshihito/BOT web/lib/command-guides.ts の ROOT_META と定数、
//! および生成データ web/data/action-guides.json（Bot 側レジストリからの
//! 生成物で、原本リポに実物があるためそのまま同梱している）。
//! TOTAL_FUNCTIONS / GAME_COUNT は生成データの件数（total / game_count）。

use std::sync::OnceLock;

use super::guides_overrides::{FUNCTION_OVERRIDES, GENRE_DESCRIPTIONS};

/// 原本: TOTAL_FUNCTIONS（生成データの総機能数）。
pub const TOTAL_FUNCTIONS: i64 = 256;
/// 原本: GAME_COUNT（生成データのゲームタイトル数）。
pub const GAME_COUNT: i64 = 48;

#[derive(Debug, Clone, Copy)]
pub struct CommandGuide {
    pub slug: &'static str,
    pub command: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
    pub description: &'static str,
    /// ホームページの機能紹介で使う紹介文。
    pub intro: &'static str,
    pub guild_only: bool,
}

/// 原本: COMMAND_GUIDES（ROOT_META と生成データのルートの合成）。
/// 表示順は ROOT_META どおり。
pub const COMMAND_GUIDES: &[CommandGuide] = &[
    CommandGuide {
        slug: "game",
        command: "/game",
        title: "ゲーム",
        summary: "遊ぶゲームを選び、ルール確認と募集を始めます。",
        description: "ゲームを選ぶと、ルールを確認してこのチャンネルで参加者を募ります。",
        intro: "人狼・ワードウルフ・UNO・大富豪など、みんなで遊べるゲームの入口です。ゲームを選ぶとルール確認と参加者募集がその場で始まり、ボタンで参加できます。今月のゲーム王を競う要素もあります。",
        guild_only: false,
    },
    CommandGuide {
        slug: "general",
        command: "/general",
        title: "一般機能",
        summary: "マネー、fujo status、AIや画像作成まで、日常的に使う機能をまとめて操作します。",
        description: "目的のジャンルを選ぶだけで、日常的に使う機能を呼び出せる操作パネルです。",
        intro: "コイン経済（AGO）を中心に、日常的に使う機能をまとめた操作パネルです。残高確認や送金、市場・工房・採掘・宝くじなどのマネー機能のほか、EXPとレベル、各種ランキング、栽培シミュレーション、占い、AIチャットや画像作成（MIQなど）まで、ここから呼び出せます。",
        guild_only: false,
    },
    CommandGuide {
        slug: "vc",
        command: "/vc",
        title: "VC・音楽",
        summary: "ボイスチャンネルへの接続、音楽、録音、通話を操作します。",
        description: "ボイスチャンネルで使う機能を、目的別のジャンルから選ぶ操作パネルです。",
        intro: "ボイスチャンネルで使う機能の操作パネルです。音楽再生（プレイリスト・立体音響・自動再生）、メッセージの読み上げ、録音・文字起こし・カラオケ、ボイスチェンジャーややまびこ、ほかのサーバーとつながるランダム通話とグローバルVCルームまで、VCまわりの遊びをまとめています。",
        guild_only: false,
    },
    CommandGuide {
        slug: "support",
        command: "/support",
        title: "サポート",
        summary: "サーバー運用、通知、イベントに関する機能を操作します。",
        description: "サーバー内で使う管理・サポート機能の操作パネルです。必要な権限があるユーザーだけが実行できます。",
        intro: "サーバー運営のための管理・サポート機能です。ミュートやメッセージの一括削除、認証・ロールパネル、各種ログ、グローバルチャットの接続、bump系サービスの更新検知（boardNotify）やSNSの新着通知、即抜けRTAの計測設定などを扱います。実行に権限が要る機能が多く、サーバー内でのみ使えます。",
        guild_only: true,
    },
    CommandGuide {
        slug: "help",
        command: "/help",
        title: "ヘルプ",
        summary: "カテゴリやコマンド名から、使い方とガイドを探します。",
        description: "迷ったときの入口です。カテゴリをたどるか、知りたいコマンドを直接指定します。",
        intro: "使い方の入口です。カテゴリをたどって機能を探したり、コマンド名を指定して、その使い方とガイドだけを表示したりできます。迷ったら、まず /help を開いてください。",
        guild_only: false,
    },
];

pub fn get_command_guide(slug: &str) -> Option<&'static CommandGuide> {
    COMMAND_GUIDES.iter().find(|g| g.slug == slug)
}

/// ジャンル1件分の解説（原本 lib/command-guides.ts の GenreGuide）。
#[derive(Debug, Clone)]
pub struct GenreGuide {
    pub slug: String,
    pub title: String,
    pub description: String,
    pub functions: Vec<FunctionGuide>,
}

/// 機能1件分の解説（原本 lib/command-guides.ts の FunctionGuide）。
#[derive(Debug, Clone)]
pub struct FunctionGuide {
    pub id: String,
    pub title: String,
    pub description: String,
    pub note: Option<String>,
}

/// 生成データの実物（原本リポ web/data/action-guides.json と同一バイト）。
const ACTION_GUIDES_JSON: &str = include_str!("action-guides.json");

fn action_roots() -> &'static Vec<serde_json::Value> {
    static ROOTS: OnceLock<Vec<serde_json::Value>> = OnceLock::new();
    ROOTS.get_or_init(|| {
        let parsed: serde_json::Value =
            serde_json::from_str(ACTION_GUIDES_JSON).expect("action-guides.json は生成物の実物");
        parsed["roots"].as_array().cloned().unwrap_or_default()
    })
}

fn genre_description_fallback(key: &str) -> Option<&'static str> {
    GENRE_DESCRIPTIONS
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| *v)
}

fn function_override(id: &str) -> Option<(Option<&'static str>, Option<&'static str>)> {
    FUNCTION_OVERRIDES
        .iter()
        .find(|(k, _, _)| *k == id)
        .map(|(_, d, n)| (*d, *n))
}

/// 原本 buildCommandGuides の1ルート分（ジャンルと機能の合成）。
/// 生成データにルートが無い場合は None。
pub fn command_genres(root: &CommandGuide) -> Option<Vec<GenreGuide>> {
    let raw = action_roots()
        .iter()
        .find(|r| r["root"].as_str() == Some(root.slug))?;
    let genres = raw["genres"].as_array()?;
    let mut out = Vec::with_capacity(genres.len());
    for genre in genres {
        let key = genre["key"].as_str().unwrap_or_default();
        let mut description = genre["description"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        if description.is_empty() {
            if let Some(fallback) = genre_description_fallback(&format!("{}:{}", root.slug, key)) {
                description = fallback.to_string();
            }
        }
        let mut functions = Vec::new();
        if let Some(features) = genre["functions"].as_array() {
            for feature in features {
                let id = feature["id"].as_str().unwrap_or_default().to_string();
                let raw_title = feature["title"].as_str().unwrap_or_default();
                let title = if root.slug == "game" {
                    raw_title.replacen("ゲーム開始: ", "", 1)
                } else {
                    raw_title.to_string()
                };
                let mut description = feature["description"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                let mut note = feature["note"].as_str().map(str::to_string);
                if let Some((desc_override, note_override)) = function_override(&id) {
                    if let Some(d) = desc_override {
                        description = d.to_string();
                    }
                    if let Some(n) = note_override {
                        note = Some(n.to_string());
                    }
                }
                functions.push(FunctionGuide {
                    id,
                    title,
                    description,
                    note,
                });
            }
        }
        out.push(GenreGuide {
            slug: key.to_string(),
            title: genre["label"].as_str().unwrap_or_default().to_string(),
            description,
            functions,
        });
    }
    Some(out)
}

/// 原本 getGenreGuide（未知のコマンド/ジャンルは None＝404）。
pub fn get_genre_guide(command: &CommandGuide, genre_slug: &str) -> Option<GenreGuide> {
    command_genres(command)?
        .into_iter()
        .find(|g| g.slug == genre_slug)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_guides_totals_match_constants() {
        let parsed: serde_json::Value = serde_json::from_str(ACTION_GUIDES_JSON).unwrap();
        assert_eq!(parsed["total"].as_i64(), Some(TOTAL_FUNCTIONS));
        assert_eq!(parsed["game_count"].as_i64(), Some(GAME_COUNT));
        let total: usize = COMMAND_GUIDES
            .iter()
            .filter_map(command_genres)
            .map(|genres| genres.iter().map(|g| g.functions.len()).sum::<usize>())
            .sum();
        assert_eq!(total as i64, TOTAL_FUNCTIONS);
    }

    #[test]
    fn genre_guides_build_like_original() {
        let game = get_command_guide("game").unwrap();
        let games = get_genre_guide(game, "games").unwrap();
        assert_eq!(games.title, "ゲーム一覧");
        assert_eq!(games.functions.len(), 49);
        // game ルートではタイトル先頭の「ゲーム開始: 」が落ちる。
        assert!(games
            .functions
            .iter()
            .all(|f| !f.title.starts_with("ゲーム開始: ")));
        let jinrou = games
            .functions
            .iter()
            .find(|f| f.id == "game:game:jinrou")
            .unwrap();
        assert_eq!(jinrou.title, "人狼");
        assert_eq!(
            jinrou.note.as_deref(),
            Some("5人以上（おすすめ6〜12人）／15〜40分")
        );

        let general = get_command_guide("general").unwrap();
        let money = get_genre_guide(general, "money").unwrap();
        assert_eq!(money.title, "マネー");
        // ジャンル説明は生成データが空のため GENRE_DESCRIPTIONS で補完される。
        assert_eq!(
            money.description,
            "コイン残高の確認や送金、受け取り、クランなど、AGOコインの基本機能をまとめています。"
        );
        // 機能説明は FUNCTION_OVERRIDES が生成データの空説明を上書きする。
        let panel = money
            .functions
            .iter()
            .find(|f| f.id == "general:money_panel")
            .unwrap();
        assert!(panel.description.starts_with("残高やレート"));
        assert!(get_genre_guide(general, "no-such-genre").is_none());
    }
}
