//! 複数ファイルで共用するユーザ向け定型文の単一の置き場（監査 #8）。
//!
//! 同じ文言が cog ごとにコピペされると、片方だけ直されるドリフトの温床になる。
//! ここにある文言を直すときは、このファイルだけを直すこと。
//!
//! 注意: 文言の内容は core/locales の翻訳キー（文字列そのもの）なので、
//! 値を変更すると翻訳が追随しなくなる。内容を変える場合は locale 側も見ること。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/messages.py:10:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/core/support/messages.py:12:0)

const FEATURE_UNAVAILABLE_CONTACT: &str =
    "この機能は現在利用できません。Botの運営に連絡してください。";

fn room_not_found(room_name: String) -> String {
    "GVC ルーム不存在文の統一形（sweep2 VC-19）。";
    format!("ルーム **{}** は存在しません。", room_name)
}

fn not_running(feature: String) -> String {
    "「現在〜は実行されていません。」の統一形（sweep2 VC-19）。";
    format!("現在{}は実行されていません。", feature)
}

const MUSIC_VC_REQUIRED: &str =
    "この操作は、Bot が接続しているボイスチャンネルに参加しているメンバーだけが行えます。";

// UNIMPLEMENTED: function voice_connection_failed: parameter `error` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/messages.py:35:0)

fn recruit_join_prompt(seconds: i64) -> String {
    "パーティーゲームの参加募集の締切文（6 cog で共用）。\n\n    後ろに人数範囲などの括弧書きが続く使い方が前提で、括弧は含まない。\n    ";
    format!("募集時間: {}秒", seconds)
}

const ROLE_HIERARCHY_ALREADY_SET: &str =
    "ロールの管理権限、または自分より上のロールが設定されています。";

const ROLE_HIERARCHY_CANNOT_SET: &str =
    "ロールの管理権限、または自分より上のロールを設定しようとしています。";

const MONEY_PANEL_NOT_LOADED: &str = "マネーパネルが読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

const MARKET_NOT_LOADED: &str = "市場機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

const MARKET_INVALID_AMOUNT: &str = "数量が正しくありません。半角数字で入力してください。";

// UNIMPLEMENTED: function market_trade_failed: parameter `reason` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/messages.py:74:0)

const ITEMS_NOT_LOADED: &str = "アイテム機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

const ITEM_INVALID_INPUT: &str =
    "入力が正しくありません。アイテム名と数量（半角数字）を確認してください。";

const ITEM_NOT_FOUND: &str = "そのアイテムは存在しません。アイテムパネルで名前を確認してください。";

// UNIMPLEMENTED: function item_action_failed: parameter `reason` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/messages.py:91:0)

const WORKSHOP_NOT_LOADED: &str = "工房機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

// UNIMPLEMENTED: function craft_action_failed: parameter `reason` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/messages.py:103:0)

// UNIMPLEMENTED: function workshop_action_failed: parameter `reason` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/messages.py:108:0)

const CIRCULATION_NOT_LOADED: &str = "採掘・宝くじ・盗みの機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

// UNIMPLEMENTED: function circulation_action_failed: parameter `reason` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/messages.py:119:0)

const GAMBLING_NOT_LOADED: &str = "ギャンブル機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

const GAMBLING_INVALID_AMOUNT: &str = "入力が正しくありません。半角数字で入力してください。";

// UNIMPLEMENTED: function gambling_action_failed: parameter `reason` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/messages.py:133:0)

const COIN_UPDATE_FAILED_RETRY: &str =
    "コインの更新に失敗しました。時間をおいて再試行してください。";

const COIN_UPDATE_FAILED_UNCHANGED: &str = "コインの更新に失敗しました。残高は変わっていません。";

const ACTION_FAILED_RETRY: &str = "実行中にエラーが発生しました。時間をおいて再試行してください。";

const PURCHASE_FAILED_RETRY: &str =
    "購入中にエラーが発生しました。時間をおいて再試行してください。";

const SETTINGS_UPDATE_FAILED: &str = "設定の更新に失敗しました。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

const DESTINATION_UPDATE_FAILED: &str = "送信先の更新に失敗しました。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

const MANAGE_GUILD_REQUIRED: &str = "この設定にはサーバー管理権限が必要です。";

const ASSIST_MANAGE_REQUIRED: &str = "この設定には「サーバーの管理」権限が必要です。";

const CALLBACK_ERROR: &str = "処理中にエラーが発生しました。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

const CLAIM_FAILED_RETRY: &str = "受け取りに失敗しました。時間をおいて再試行してください。";

fn feature_not_loaded(feature: String) -> String {
    "未読込文の統一形（sweep2 GEN-04）。個別定数が無い機能はこちらを使う。";
    format!("{}が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。", feature)
}

const PAY_MIN_AMOUNT: &str = "1コイン以上を指定してください。";

const PAY_TO_SELF: &str = "自分自身に送金することはできません。";

const PAY_TO_BOT: &str = "Bot には送金できません。";

const REFUND_FAILED_CONTACT: &str = "返金に失敗しました。Botの運営に連絡してください。";

fn main() {
    let mut VOICE_NOT_JOINED = format!(
        "{} ボイスチャンネルに参加してから実行してください。",
        FAILED
    );
}
