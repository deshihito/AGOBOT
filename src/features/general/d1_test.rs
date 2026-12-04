//! d1-omni 応答テストの配線（!d1ping、許可ユーザー専用）。
//! 元: src/core/general/d1_test/cog.py（D1TestCog.d1ping）。
//!
//! 応答が無ければ systemd サービス llama-d1-omni の起動を試みる。
//! エンドポイントは環境変数 D1_ENDPOINT で上書きできる
//! （logic 側の注記どおり配線側の責務）。

use std::time::{Duration, Instant};

use crate::features::{Context, Error};
use crate::logic::general::d1_test as logic;
use crate::logic::support::terminal::is_allowed_user;
use crate::shared::http::{HttpRequest, HttpTransport, ReqwestTransport};

fn endpoint() -> String {
    std::env::var("D1_ENDPOINT")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| logic::DEFAULT_D1_ENDPOINT.to_string())
}

/// テスト送信。（成功, 応答時間ms）。失敗時の応答時間は 0.0。
async fn test_response() -> (bool, f64) {
    let payload: serde_json::Value =
        serde_json::from_str(logic::test_payload_json()).unwrap_or(serde_json::Value::Null);
    let request = HttpRequest::post_json(endpoint(), &payload)
        .timeout(Duration::from_secs_f64(logic::D1_TIMEOUT_SECONDS));
    let started = Instant::now();
    match ReqwestTransport.request(request).await {
        Ok(response) => {
            if logic::judge_response(response.status) {
                (true, started.elapsed().as_secs_f64() * 1000.0)
            } else {
                (false, 0.0)
            }
        }
        Err(_) => (false, 0.0),
    }
}

/// systemd サービスの起動。終了コード 0 で成功。
async fn start_service() -> bool {
    let output = tokio::process::Command::new("sudo")
        .args(["systemctl", "start", logic::D1_SERVICE_NAME])
        .output()
        .await;
    matches!(output, Ok(out) if out.status.success())
}

/// !d1ping: d1-omni サーバーの応答テストと自動起動（許可ユーザー専用）。
#[poise::command(prefix_command, rename = "d1ping")]
pub async fn d1ping(ctx: Context<'_>) -> Result<(), Error> {
    if !is_allowed_user(ctx.author().id.get()) {
        return Ok(());
    }
    let (running, elapsed_ms) = test_response().await;
    if running {
        ctx.say(logic::running_message(elapsed_ms)).await?;
        return Ok(());
    }
    ctx.say(logic::not_running_message()).await?;
    if start_service().await {
        ctx.say(logic::started_message()).await?;
    } else {
        ctx.say(logic::start_failed_message()).await?;
    }
    Ok(())
}
