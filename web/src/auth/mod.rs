//! 認証/セッション基盤。
//!
//! 原本: deshihito/BOT web/lib/auth.ts（セッション Cookie の署名・検証、
//! OAuth 補助）と web/lib/dashboard.ts のサーバー側セッションレコード
//! （web_sessions 名前空間）。セッション形式は原本と互換:
//! `base64url(JSON payload) + "." + base64url(HMAC-SHA256)`。

pub mod session;
pub mod web_sessions;
