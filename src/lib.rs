//! AGO BOT (Rust) ライブラリ層。
//! 純粋ロジック（logic）と Discord 配線（features）はここから公開し、
//! バイナリ（main.rs）は起動だけを担う。
pub mod features;
pub mod logic;
pub mod shared;
