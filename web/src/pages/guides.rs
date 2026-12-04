//! コマンド解説（/commands）のサイト側メタ情報。
//!
//! 原本: deshihito/BOT web/lib/command-guides.ts の ROOT_META と定数。
//! 機能一覧・ジャンル構成の正は Bot 側レジストリから生成される
//! web/data/action-guides.json だが、その生成ファイルは棚卸しキャッシュに
//! 含まれていないため、ここではルート（コマンド）単位のメタ情報だけを持つ。
//! TOTAL_FUNCTIONS / GAME_COUNT は生成データの件数から導出される値で、
//! Bot レジストリの規模（アクション256件・ゲーム48本）を置いている。
//! ジャンル別ページ（/commands/{command}/{genre}）は生成データが要るため未実装。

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
