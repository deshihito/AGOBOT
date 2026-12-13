//! 複数ファイルで共用するユーザ向け定型文の単一の置き場（監査 #8）。
//!
//! 同じ文言が cog ごとにコピペされると、片方だけ直されるドリフトの温床になる。
//! ここにある文言を直すときは、このファイルだけを直すこと。
//!
//! 注意: 文言の内容は core/locales の翻訳キー（文字列そのもの）なので、
//! 値を変更すると翻訳が追随しなくなる。内容を変える場合は locale 側も見ること。

use serde_json::Value;

fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}

// from __future__ import annotations (compile-time only)

pub use crate::core::support::emojis::FAILED;

pub const FEATURE_UNAVAILABLE_CONTACT: &str =
    "この機能は現在利用できません。Botの運営に連絡してください。";

pub fn room_not_found(room_name: String) -> String {
    format!("ルーム **{}** は存在しません。", room_name)
}

pub fn not_running(feature: String) -> String {
    format!("現在{}は実行されていません。", feature)
}

pub const MUSIC_VC_REQUIRED: &str =
    "この操作は、Bot が接続しているボイスチャンネルに参加しているメンバーだけが行えます。";

pub fn voice_connection_failed(error: &Value) -> String {
    format!(
        "{} ボイス接続に失敗しました: `{}`",
        FAILED,
        __str_of(&error)
    )
}

pub fn recruit_join_prompt(seconds: i64) -> String {
    format!("募集時間: {}秒", seconds)
}

pub const ROLE_HIERARCHY_ALREADY_SET: &str =
    "ロールの管理権限、または自分より上のロールが設定されています。";

pub const ROLE_HIERARCHY_CANNOT_SET: &str =
    "ロールの管理権限、または自分より上のロールを設定しようとしています。";

pub const MONEY_PANEL_NOT_LOADED: &str = "マネーパネルが読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

pub const MARKET_NOT_LOADED: &str = "市場機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

pub const MARKET_INVALID_AMOUNT: &str = "数量が正しくありません。半角数字で入力してください。";

pub fn market_trade_failed(reason: &Value) -> String {
    format!("{} {}", FAILED, __str_of(&reason))
}

pub const ITEMS_NOT_LOADED: &str = "アイテム機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

pub const ITEM_INVALID_INPUT: &str =
    "入力が正しくありません。アイテム名と数量（半角数字）を確認してください。";

pub const ITEM_NOT_FOUND: &str =
    "そのアイテムは存在しません。アイテムパネルで名前を確認してください。";

pub fn item_action_failed(reason: &Value) -> String {
    format!("{} {}", FAILED, __str_of(&reason))
}

pub const WORKSHOP_NOT_LOADED: &str = "工房機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

pub fn craft_action_failed(reason: &Value) -> String {
    format!("{} {}", FAILED, __str_of(&reason))
}

pub fn workshop_action_failed(reason: &Value) -> String {
    format!("{} {}", FAILED, __str_of(&reason))
}

pub const CIRCULATION_NOT_LOADED: &str = "採掘・宝くじ・盗みの機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

pub fn circulation_action_failed(reason: &Value) -> String {
    format!("{} {}", FAILED, __str_of(&reason))
}

pub const GAMBLING_NOT_LOADED: &str = "ギャンブル機能が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

pub const GAMBLING_INVALID_AMOUNT: &str = "入力が正しくありません。半角数字で入力してください。";

pub fn gambling_action_failed(reason: &Value) -> String {
    format!("{} {}", FAILED, __str_of(&reason))
}

pub const COIN_UPDATE_FAILED_RETRY: &str =
    "コインの更新に失敗しました。時間をおいて再試行してください。";

pub const COIN_UPDATE_FAILED_UNCHANGED: &str =
    "コインの更新に失敗しました。残高は変わっていません。";

pub const ACTION_FAILED_RETRY: &str =
    "実行中にエラーが発生しました。時間をおいて再試行してください。";

pub const PURCHASE_FAILED_RETRY: &str =
    "購入中にエラーが発生しました。時間をおいて再試行してください。";

pub const SETTINGS_UPDATE_FAILED: &str = "設定の更新に失敗しました。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

pub const DESTINATION_UPDATE_FAILED: &str = "送信先の更新に失敗しました。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

pub const MANAGE_GUILD_REQUIRED: &str = "この設定にはサーバー管理権限が必要です。";

pub const ASSIST_MANAGE_REQUIRED: &str = "この設定には「サーバーの管理」権限が必要です。";

pub const CALLBACK_ERROR: &str = "処理中にエラーが発生しました。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。";

pub const CLAIM_FAILED_RETRY: &str = "受け取りに失敗しました。時間をおいて再試行してください。";

pub fn feature_not_loaded(feature: String) -> String {
    format!("{}が読み込まれていません。時間をおいて再度お試しください。解決しない場合はBotの運営に連絡してください。", feature)
}

pub const PAY_MIN_AMOUNT: &str = "1コイン以上を指定してください。";

pub const PAY_TO_SELF: &str = "自分自身に送金することはできません。";

pub const PAY_TO_BOT: &str = "Bot には送金できません。";

pub const REFUND_FAILED_CONTACT: &str = "返金に失敗しました。Botの運営に連絡してください。";

pub fn main() {
    let mut VOICE_NOT_JOINED = format!(
        "{} ボイスチャンネルに参加してから実行してください。",
        FAILED
    );
}
