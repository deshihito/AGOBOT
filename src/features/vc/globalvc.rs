//! グローバルVCの Discord 配線（入口のみ・中継は未配線）。
//! 元: core/vc/globalvc/entry.py（GlobalVCCog）と配下の
//!     connect.py / rooms.py / manage.py / chat.py / audio.py ほか
//!
//! TODO: グローバルVC は「複数サーバーの VC を1つの部屋として音声中継する」
//! 機能で、Python 版は voice_recv の受信 PCM を部屋参加中の全接続へ
//! ミックスして流し込む専用の音声パイプライン（audio.py）を持つ。
//! ロジック層（logic::vc::globalvc）には部屋・テーマ・ジッタバッファ等の
//! 純粋ロジックは移植済みだが、Songbird 側で「受信した PCM を任意タイミング
//! で他接続へ流す」実行部（入力ストリームの動的供給）を組む必要があり、
//! 本バッチでは配線していない。入口は Python 版の機能が存在しない場合と
//! 同じく「利用できません」を返す。
//!
//! あわせて未配線のもの:
//! - ルームの作成/削除/テーマ/言語設定（rooms / manage）
//! - テキストチャット連携（chat.py / textlink.py）
//! - ルームの再起動復旧（restore.py）

use crate::features::{Context, Error};

/// 利用できない旨の文（hub 側の「読み込まれていません」に相当する案内）。
pub const UNAVAILABLE_MESSAGE: &str = "グローバルVCは Rust 版ではまだ利用できません。";

/// /voice community（global）の入口（元: _global_impl）。
pub async fn global_impl(ctx: Context<'_>, _action: &str) -> Result<(), Error> {
    ctx.send(
        poise::CreateReply::default()
            .content(UNAVAILABLE_MESSAGE)
            .ephemeral(true),
    )
    .await?;
    Ok(())
}

/// /voice global_rooms の入口（元: hub.voice_global_rooms）。
pub async fn global_rooms_impl(ctx: Context<'_>) -> Result<(), Error> {
    ctx.send(
        poise::CreateReply::default()
            .content(UNAVAILABLE_MESSAGE)
            .ephemeral(true),
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_message_is_set() {
        assert!(UNAVAILABLE_MESSAGE.contains("グローバルVC"));
    }
}
