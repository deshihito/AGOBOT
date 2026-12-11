//! コマンドカタログ（core/help/help/command_catalog.py）に合わせる、人が決める情報。
//!
//! コマンドを追加したら、COMMAND_META に "/名前"（スラッシュ）か "!名前"（プレフィックス）の
//! キーで 1 行足してください。足し忘れると tests/test_command_catalog.py が知らせます。
//!
//! 各項目で使えるキー（category 以外は省略できる）
//! - category: CATEGORIES の id
//! - summary: 一覧に出す 1 行の説明（コマンドの description が空・分かりにくいときに上書き）
//! - usage: 使い方の例（省略すると引数から自動で作る）
//! - options: {"引数名": "説明"}（プレフィックスコマンドの引数には説明が付いていないので、ここで補う）
//! - permissions: 自動で読み取れない権限（コマンドの中で確かめている場合など）
//! - hidden: True にすると /help や Web の一覧に出さない（デバッグ用・持ち主専用など）
//! - guide: 詳しい説明（Markdown）
//! - guide_key: core/game/hub/game_guides.py の GAME_GUIDES のキー。そのゲームのルール説明を guide として使う

use std::collections::HashMap;

// from __future__ import annotations (compile-time only)

pub const OPTIONAL_COMMANDS: &[(&str, &str)] = &[
    (
        "/judge",
        "needle3 が入っている環境（ラズパイ）でだけ読み込まれる",
    ),
    ("/game", "パーティーゲームの入口"),
];

// UNIMPLEMENTED: function game_guides: return type annotation has no Rust equivalent in v1 (core/help/help/command_meta.py:159:0)

// UNIMPLEMENTED: function `resolve_guide` has unannotated parameter(s): meta (core/help/help/command_meta.py:168:0)

pub fn main() {
    let mut CATEGORIES = vec![HashMap::from([("id".to_string(), "support"), ("label".to_string(), "サポート"), ("description".to_string(), "ヘルプ、サーバーをまたぐグローバルチャット、匿名のつぶやき、fujo statusなど、サーバー生活を便利にする機能です。"), ("guide".to_string(), "## はじめに\n`/help` でカテゴリごとのコマンド一覧を見られます。`/help command:` にコマンド名を入れると、そのコマンドの使い方だけを表示します。\n\n## グローバルチャット\nつないだチャンネルの発言が、ほかのサーバーの接続先へ届きます。チャンネルの接続・解除と荒らし対策（NG ワード・ブロック）は `/support` の「グローバルチャット」から設定します。通話のルームの作成・参加は `/vc` の「グローバルVCルーム」から行います。\n\n## 隠し機能: 今北産業\n会話の途中で「今北産業」と送ると、直近の会話を最大3行で要約します。")]), HashMap::from([("id".to_string(), "economy"), ("label".to_string(), "コイン"), ("description".to_string(), "サーバー共通のコイン（AGO）を稼ぎ、使い、増やすための機能です。"), ("guide".to_string(), "## コインのしくみ\nはじめて `/general` の「プレイヤー状況」を使うと 10 AGO もらえます。残高の確認、ほかの人への送金、保有ランキングは、すべて `/general` の「マネー」から行います。\n\n## コインの使い道\n「マネー」では、アゴトークンを市場で売買したり、アイテムや宝箱の売買、工房での生産と合成ができます。採掘や宝くじで増やすこともできますが、宝くじは外れると賭けた分を失います。ほかの人から盗む機能もありますが、失敗すると罰金があるので注意してください。\n\n## 数字当て\n`/game` の「数字当て」は 1〜3 の数字を当てるゲームです。当たると賭け額の 2.8 倍がもらえ、外れると 1.5 倍が引かれます。負けても残高がマイナスにならない額までしか賭けられません。")]), HashMap::from([("id".to_string(), "game"), ("label".to_string(), "パーティーゲーム"), ("description".to_string(), "人狼・ワードウルフ・UNO・ダウト・NGワード・お題しりとり・じゃんけん・Wordle・神経衰弱・ババ抜き・大富豪など、チャンネルのみんなで遊べるゲームです。"), ("guide".to_string(), "## 遊び方\nそれぞれのゲームのコマンドを実行すると参加者の募集が始まり、ボタンで参加できます。ルールは各コマンドの「ガイド」で確認できます。\n\n## 人数の目安\n人狼は 5 人以上、ワードウルフとダウトは 3 人以上、UNO は 2 人以上で遊べます。")]), HashMap::from([("id".to_string(), "voice"), ("label".to_string(), "ボイス・音楽"), ("description".to_string(), "ボイスチャンネルでの音楽再生と、録音・文字起こし・ボイスチェンジャー・他サーバーとの通話など、`/vc` の機能です。"), ("guide".to_string(), "## はじめに\n先に自分がボイスチャンネルに入ってから `/vc` を実行してください。音楽の再生は `/vc` の「音楽」にある音楽操作パネルから行い、URL・検索語・音声ファイルの再生、一時停止・キュー・音響設定・プレイリスト操作まで実行できます。パネルの自動再生を ON にすると、キューが尽きたときに VC にいる人のリクエスト履歴などから自動で曲を補充します。録音・やまびこ・文字起こし・カラオケ、ボイスチェンジャー、読み上げ、ランダム通話・グローバルVCも、すべて `/vc` のジャンルから選べます。\n\n## 注意\n音楽とボイスの機能は、どれも Bot の接続を 1 つ使います。ほかの機能が使用中のときは断られるので、`/vc` の「VC接続」にある「状態」で何が使っているかを確かめ、終わってから（または「退出」してから）実行してください。録音を始めると、チャンネルに「録音を開始しました」と表示されます。誰もいない状態が 3 分続くと Bot は自動で退出します。")]), serde_json::json!({ "id": "fun", "label": "おたのしみ・AI", "description": "画像生成、AI との会話、チャンネルの雰囲気分析、検索リンク、暗算・ダンジョンなどのひとりで遊べる機能です。", "guide": () }), HashMap::from([("id".to_string(), "admin"), ("label".to_string(), "サーバー管理"), ("description".to_string(), "認証パネル、メッセージの一括削除、ミュートなど、管理者向けの機能です。多くは管理用の権限が必要です。"), ("guide".to_string(), "## はじめに\nサーバー設定ウィザード（`/setup`）は廃止されました。グローバルチャットの接続・解除と荒らし対策は `/support` の「グローバルチャット」から設定できます。認証等は、既存の設定がある場合に限り引き続き動作します。")])];
    // UNIMPLEMENTED: annotated assignment `COMMAND_META` has an unsupported type annotation (core/help/help/command_meta.py:103:0)
}
