//! DB アクセス基盤。
//!
//! 原本: deshihito/BOT web/lib/bot-api.ts。DB へは Supabase を直接叩かず、
//! BOT 自前 API（BOT_API_BASE_URL、Bearer BOT_API_KEY）越しに
//! /v1/query（テーブル操作）と /v1/rpc（許可 RPC）を呼ぶ。
//! 大きな整数は weblib::dashboard_core の番兵文字列で受け渡す。

pub mod bot_api;
