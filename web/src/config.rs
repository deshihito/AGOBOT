//! 起動設定（環境変数）。
//!
//! 原本: deshihito/BOT web/（Next.js）。Next 版はラッパーが 127.0.0.1:3000 で受けて
//! Next 本体（127.0.0.1:3100）へ流す構成だった。Rust 版は単体で待ち受けるため、
//! 待ち受けは HOST / PORT で差し替え可能にし、既定は公開側の 3000 番にする。
//! ビルド状態ファイルのパスは原本の AGOBOT_BUILD_STATUS_PATH をそのまま踏襲する
//! （原本: web/lib/build-status-server.ts、既定値は web/lib/build-status.ts）。

use std::path::PathBuf;

/// 原本 web/lib/build-status.ts の BUILD_STATUS_DEFAULT_PATH と同一。
pub const BUILD_STATUS_DEFAULT_PATH: &str = "/srv/supabase-data/agobot-web/build-status.json";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub host: String,
    pub port: u16,
    /// 静的資産（原本 web/public 相当）の配信元ディレクトリ。
    pub static_dir: PathBuf,
    /// ビルド状態 JSON のパス（/api/build-status が読む）。
    pub build_status_path: PathBuf,
    /// BOT 自前 API のベース URL（原本: BOT_API_BASE_URL、lib/bot-api.ts）。
    pub bot_api_base_url: Option<String>,
    /// BOT 自前 API のキー（原本: BOT_API_KEY）。コードには埋め込まない。
    pub bot_api_key: Option<String>,
    /// Discord OAuth（原本: DISCORD_CLIENT_ID / DISCORD_CLIENT_SECRET /
    /// DISCORD_REDIRECT_URI、lib/auth.ts）。
    pub discord_client_id: Option<String>,
    pub discord_client_secret: Option<String>,
    pub discord_redirect_uri: Option<String>,
    /// セッション署名鍵の上書き（原本: DISCORD_SESSION_SECRET）。
    pub discord_session_secret: Option<String>,
    /// 広告審査オーナーの Discord ID（原本: OWNER_DISCORD_ID、lib/ads.ts）。
    /// 数字のみのときだけ有効として扱うのは利用側（owner_discord_id）。
    pub owner_discord_id: Option<String>,
    /// Google OAuth（原本: GOOGLE_CLIENT_ID / GOOGLE_CLIENT_SECRET /
    /// GOOGLE_REDIRECT_URI、lib/auth.ts の isGoogleConfigured）。
    pub google_client_id: Option<String>,
    pub google_client_secret: Option<String>,
    pub google_redirect_uri: Option<String>,
    /// Coder 実行サービス（原本: BOT_CODER_BASE_URL / CODER_SERVICE_SHARED_SECRET、
    /// app/api/coder/run/route.ts）。
    pub coder_base_url: Option<String>,
    pub coder_service_secret: Option<String>,
    /// One Prompter のユーザーキー暗号鍵（原本: ONE_PROMPTER_KEY_SECRET、
    /// lib/one-prompter/one-prompter-user-key.ts）。
    pub one_prompter_key_secret: Option<String>,
    /// DeepAI Code（原本: DEEPAI_CODE_API_KEY / DEEPAI_API_KEY /
    /// DEEPAI_CODE_BASE_URL、lib/deepai-code.ts）。
    pub deepai_code_api_key: Option<String>,
    pub deepai_api_key: Option<String>,
    pub deepai_code_base_url: Option<String>,
    /// One Prompter の生成モデル上書き（原本: ONE_PROMPTER_MODEL、
    /// lib/one-prompter/one-prompter-server.ts。既定は muse-ember）。
    pub one_prompter_model: Option<String>,
    /// viewslopper の外観採点モデル上書き（原本: VIEWSLOPPER_VISION_MODEL、
    /// lib/viewslopper/viewslopper-server.ts）。
    pub viewslopper_vision_model: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 3000,
            static_dir: PathBuf::from("public"),
            build_status_path: PathBuf::from(BUILD_STATUS_DEFAULT_PATH),
            bot_api_base_url: None,
            bot_api_key: None,
            discord_client_id: None,
            discord_client_secret: None,
            discord_redirect_uri: None,
            discord_session_secret: None,
            owner_discord_id: None,
            google_client_id: None,
            google_client_secret: None,
            google_redirect_uri: None,
            coder_base_url: None,
            coder_service_secret: None,
            one_prompter_key_secret: None,
            deepai_code_api_key: None,
            deepai_api_key: None,
            deepai_code_base_url: None,
            one_prompter_model: None,
            viewslopper_vision_model: None,
        }
    }
}

impl Config {
    /// 原本 lib/auth.ts の sessionSecret():
    /// DISCORD_SESSION_SECRET || DISCORD_CLIENT_SECRET || ""。
    pub fn session_secret(&self) -> &str {
        self.discord_session_secret
            .as_deref()
            .or(self.discord_client_secret.as_deref())
            .unwrap_or("")
    }

    /// 原本 lib/auth.ts の isDiscordConfigured()。
    pub fn is_discord_configured(&self) -> bool {
        self.discord_client_id.is_some()
            && self.discord_client_secret.is_some()
            && self.discord_redirect_uri.is_some()
    }

    /// 原本 lib/bot-api.ts の isBotApiConfigured()。
    pub fn is_bot_api_configured(&self) -> bool {
        self.bot_api_base_url.is_some() && self.bot_api_key.is_some()
    }

    /// 原本 lib/auth.ts の isGoogleConfigured()。
    pub fn is_google_configured(&self) -> bool {
        self.google_client_id.is_some()
            && self.google_client_secret.is_some()
            && self.google_redirect_uri.is_some()
    }

    /// 原本 lib/deepai-code.ts の deepaiApiKeys(): DEEPAI_CODE_API_KEY を
    /// 優先し、無ければ DEEPAI_API_KEY（どちらも trim 済みの非空のみ）。
    pub fn deepai_api_key(&self) -> Option<&str> {
        self.deepai_code_api_key
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .or_else(|| {
                self.deepai_api_key
                    .as_deref()
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
            })
    }

    /// 原本 lib/deepai-code.ts の deepaiBaseUrl()（既定 https://api.deepai.org、
    /// 末尾スラッシュ除去）。
    pub fn deepai_base_url(&self) -> String {
        let base = self
            .deepai_code_base_url
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .unwrap_or("https://api.deepai.org");
        base.trim_end_matches('/').to_string()
    }
}

impl Config {
    /// プロセス環境変数から読む。
    pub fn from_env() -> Self {
        Self::from_pairs(std::env::vars())
    }

    /// テスト可能なようにキー/値の列から組み立てる。不正な PORT は既定値に倒す。
    pub fn from_pairs<I, K, V>(pairs: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<str>,
        V: AsRef<str>,
    {
        let mut config = Config::default();
        for (key, value) in pairs {
            let value = value.as_ref();
            match key.as_ref() {
                "HOST" if !value.is_empty() => config.host = value.to_string(),
                "PORT" => {
                    if let Ok(port) = value.parse::<u16>() {
                        config.port = port;
                    }
                }
                "AGOBOT_WEB_STATIC_DIR" if !value.is_empty() => {
                    config.static_dir = PathBuf::from(value);
                }
                "AGOBOT_BUILD_STATUS_PATH" if !value.is_empty() => {
                    config.build_status_path = PathBuf::from(value);
                }
                // 秘密系は空文字列を未設定として扱う（原本の `|| ""` / Boolean
                // 判定で空は falsy になるのと揃える）。
                "BOT_API_BASE_URL" if !value.is_empty() => {
                    config.bot_api_base_url = Some(value.to_string());
                }
                "BOT_API_KEY" if !value.is_empty() => {
                    config.bot_api_key = Some(value.to_string());
                }
                "DISCORD_CLIENT_ID" if !value.is_empty() => {
                    config.discord_client_id = Some(value.to_string());
                }
                "DISCORD_CLIENT_SECRET" if !value.is_empty() => {
                    config.discord_client_secret = Some(value.to_string());
                }
                "DISCORD_REDIRECT_URI" if !value.is_empty() => {
                    config.discord_redirect_uri = Some(value.to_string());
                }
                "DISCORD_SESSION_SECRET" if !value.is_empty() => {
                    config.discord_session_secret = Some(value.to_string());
                }
                "OWNER_DISCORD_ID" if !value.is_empty() => {
                    config.owner_discord_id = Some(value.to_string());
                }
                "GOOGLE_CLIENT_ID" if !value.is_empty() => {
                    config.google_client_id = Some(value.to_string());
                }
                "GOOGLE_CLIENT_SECRET" if !value.is_empty() => {
                    config.google_client_secret = Some(value.to_string());
                }
                "GOOGLE_REDIRECT_URI" if !value.is_empty() => {
                    config.google_redirect_uri = Some(value.to_string());
                }
                "BOT_CODER_BASE_URL" if !value.is_empty() => {
                    config.coder_base_url = Some(value.to_string());
                }
                "CODER_SERVICE_SHARED_SECRET" if !value.is_empty() => {
                    config.coder_service_secret = Some(value.to_string());
                }
                "ONE_PROMPTER_KEY_SECRET" if !value.is_empty() => {
                    config.one_prompter_key_secret = Some(value.to_string());
                }
                "DEEPAI_CODE_API_KEY" if !value.is_empty() => {
                    config.deepai_code_api_key = Some(value.to_string());
                }
                "DEEPAI_API_KEY" if !value.is_empty() => {
                    config.deepai_api_key = Some(value.to_string());
                }
                "DEEPAI_CODE_BASE_URL" if !value.is_empty() => {
                    config.deepai_code_base_url = Some(value.to_string());
                }
                "ONE_PROMPTER_MODEL" if !value.is_empty() => {
                    config.one_prompter_model = Some(value.to_string());
                }
                "VIEWSLOPPER_VISION_MODEL" if !value.is_empty() => {
                    config.viewslopper_vision_model = Some(value.to_string());
                }
                _ => {}
            }
        }
        config
    }

    pub fn bind_addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_production_shape() {
        let config = Config::default();
        assert_eq!(config.bind_addr(), "127.0.0.1:3000");
        assert_eq!(
            config.build_status_path,
            PathBuf::from("/srv/supabase-data/agobot-web/build-status.json")
        );
    }

    #[test]
    fn env_overrides_apply() {
        let config = Config::from_pairs([
            ("PORT", "3100"),
            ("HOST", "0.0.0.0"),
            ("AGOBOT_WEB_STATIC_DIR", "/srv/www"),
            ("AGOBOT_BUILD_STATUS_PATH", "/tmp/status.json"),
        ]);
        assert_eq!(config.bind_addr(), "0.0.0.0:3100");
        assert_eq!(config.static_dir, PathBuf::from("/srv/www"));
        assert_eq!(config.build_status_path, PathBuf::from("/tmp/status.json"));
    }

    #[test]
    fn invalid_port_falls_back_to_default() {
        let config = Config::from_pairs([("PORT", "not-a-port")]);
        assert_eq!(config.port, 3000);
    }

    #[test]
    fn secret_envs_and_derived_flags() {
        let config = Config::from_pairs([
            ("BOT_API_BASE_URL", "http://127.0.0.1:8080/"),
            ("BOT_API_KEY", "key"),
            ("DISCORD_CLIENT_ID", "cid"),
            ("DISCORD_CLIENT_SECRET", "csecret"),
            (
                "DISCORD_REDIRECT_URI",
                "https://agobot.app/api/auth/discord/callback",
            ),
        ]);
        assert!(config.is_bot_api_configured());
        assert!(config.is_discord_configured());
        // DISCORD_SESSION_SECRET 未設定ならクライアントシークレットへ落ちる。
        assert_eq!(config.session_secret(), "csecret");

        let config = Config::from_pairs([
            ("DISCORD_CLIENT_SECRET", "csecret"),
            ("DISCORD_SESSION_SECRET", "ssecret"),
            ("BOT_API_KEY", ""),
        ]);
        assert_eq!(config.session_secret(), "ssecret");
        // 空文字列は未設定扱い。
        assert_eq!(config.bot_api_key, None);
        assert!(!config.is_bot_api_configured());
        assert!(!config.is_discord_configured());
    }
}
