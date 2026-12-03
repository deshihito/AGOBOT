//! d1-omni サーバーの応答テストのロジック部。
//! 元: core/general/d1_test/cog.py
//!
//! HTTP 送信・systemd 起動・権限チェック後の Discord 送信は配線側の
//! 責務とし、ここでは次を移植する:
//! - テストリクエストのペイロード
//! - 応答の成功判定（HTTP 200 のみ）と表示文言の整形
//!
//! Python 版との差分:
//! - エンドポイントは DEFAULT_D1_ENDPOINT（core/game/hub/autoplay.py）
//!   を正とし、環境変数 D1_ENDPOINT による上書きは配線側で行う。

/// 既定のエンドポイント（core/game/hub/autoplay.py の
/// DEFAULT_D1_ENDPOINT）。
pub const DEFAULT_D1_ENDPOINT: &str = "http://127.0.0.1:8082/v1/systemone";
/// 起動対象の systemd サービス名。
pub const D1_SERVICE_NAME: &str = "llama-d1-omni";
/// テスト送信のタイムアウト（秒）。
pub const D1_TIMEOUT_SECONDS: f64 = 3.0;

/// テストリクエストのペイロード（JSON 文字列）。
/// aiohttp の json= 送信（json.dumps の既定区切り）と同じ形式。
pub fn test_payload_json() -> &'static str {
    "{\"state\": \"ping\", \"questions\": {\"ping\": {\"type\": \"noul\", \"instructions\": \"Is this a test?\"}}}"
}

/// 応答の成功判定（ステータス 200 のみ成功。それ以外と例外は失敗で
/// 応答時間は 0.0 になる）。
pub fn judge_response(status: u16) -> bool {
    status == 200
}

/// 稼働中の表示文言（応答時間は小数2桁 ms）。
pub fn running_message(elapsed_ms: f64) -> String {
    format!(
        "**[d1-omni]** サーバーは稼働中です。\n応答速度: `{:.2} ms`",
        elapsed_ms
    )
}

/// 応答が確認できないときの表示文言。
pub fn not_running_message() -> &'static str {
    "**[d1-omni]** 応答が確認できませんでした。サービスを起動します..."
}

/// 起動リクエスト送信後の表示文言。
pub fn started_message() -> &'static str {
    "起動リクエストを送信しました。モデルロード完了まで数秒お待ちください。"
}

/// 起動失敗時の表示文言。
pub fn start_failed_message() -> &'static str {
    "起動コマンドの実行に失敗しました。`sudoers` の権限設定を確認してください。"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_and_endpoint() {
        assert_eq!(DEFAULT_D1_ENDPOINT, "http://127.0.0.1:8082/v1/systemone");
        assert_eq!(D1_SERVICE_NAME, "llama-d1-omni");
        assert_eq!(
            test_payload_json(),
            "{\"state\": \"ping\", \"questions\": {\"ping\": {\"type\": \"noul\", \"instructions\": \"Is this a test?\"}}}"
        );
    }

    #[test]
    fn judge_and_format() {
        assert!(judge_response(200));
        assert!(!judge_response(404));
        assert!(!judge_response(500));
        // Python 原本の f"{value:.2f}" 実測と一致する整形。
        assert_eq!(
            running_message(12.345),
            "**[d1-omni]** サーバーは稼働中です。\n応答速度: `12.35 ms`"
        );
        assert_eq!(
            running_message(0.005),
            "**[d1-omni]** サーバーは稼働中です。\n応答速度: `0.01 ms`"
        );
    }
}
