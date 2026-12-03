//! agobot-web の起動エントリ。
//!
//! 原本: deshihito/BOT web/（Next.js、本番は systemd ラッパー経由で起動）。
//! 設定は環境変数（config.rs 参照）。Ctrl-C で graceful shutdown する。

use agobot_web::config::Config;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "agobot_web=info,tower_http=info".into()),
        )
        .init();

    let config = Config::from_env();
    let addr = config.bind_addr();
    let app = agobot_web::app(config);

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| panic!("{addr} に bind できません: {e}"));
    tracing::info!("agobot-web listening on http://{addr}");
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("サーバーが異常終了しました");
}
