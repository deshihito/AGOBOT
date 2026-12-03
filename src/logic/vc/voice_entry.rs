//! /voice グループの入口モジュールの構成（再エクスポート集約）。
//! 元: core/vc/voice_entry.py（全体）
//!
//! このモジュール自体は純粋ロジックを持たず、core/vc/common.py・
//! hub.py・trigger.py・tts.py の公開名を集約し、setup で 3 つの Cog を
//! 登録するだけ。公開名の実体は common / hub / trigger の各モジュールに
//! 移植済み（tts は本バッチの対象外）。
//!
//! ここでは setup が登録する Cog の順序だけを固定する。

/// setup(bot) が bot.add_cog する Cog クラス名（登録順）。
pub const ENTRY_COGS: &[&str] = &["VoiceHub", "TTSCog", "VoiceTriggerCog"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_cogs_order() {
        assert_eq!(ENTRY_COGS, ["VoiceHub", "TTSCog", "VoiceTriggerCog"]);
    }
}
