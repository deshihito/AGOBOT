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
}

impl Default for Config {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 3000,
            static_dir: PathBuf::from("public"),
            build_status_path: PathBuf::from(BUILD_STATUS_DEFAULT_PATH),
        }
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
}
