//! VC カテゴリの入口（cogs/vc.py）。
//!
//! このファイルは VC 系すべての機能をまとめて読み込む唯一の extension。
//! 実装は全て core/vc/ 側にあり、ここでは「どの機能が・どこに実装されて
//! いるか」の対応表と、各機能の setup の呼び出しだけを持つ。
//!
//! 対応表（機能 → 実装モジュール → 登録される Cog）
//!     music         core/vc/music/entry.py          VoiceCog
//!     voice         core/vc/voice_entry.py          VoiceHub / TTSCog / VoiceTriggerCog
//!     global_vc     core/vc/globalvc/entry.py       GlobalVCCog
//!     rec           core/vc/rec/entry.py            RecordingCog
//!     saito         core/vc/saito.py                SaitoRelay
//!     transcription core/vc/transcription/entry.py  TranscriptionCog
//!     voicechanger  core/vc/voicechanger/entry.py   VoiceChangerCog
//!     karaoke       core/vc/karaoke/entry.py        KaraokeCog
//!     radio         core/vc/radio.py                RadioCog
//!
//! 旧 cogs/sio_*.py の入口ファイルは廃止され、その本体（Cog の合成クラスや
//! setup）は各機能フォルダの entry.py へ移設した（saito のみ実装本体
//! core/vc/saito.py に setup を同居）。他モジュールから入口経由で参照
//! されていた名前は、このファイルから再輸出する。

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `discord` has no Rust mapping (cogs/vc.py:26:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (cogs/vc.py:27:0)

// UNIMPLEMENTED: project import `core.vc.music.entry` has unresolved symbol(s): VoiceCog (cogs/vc.py:33:0)

// UNIMPLEMENTED: project import `core.vc.radio` has unresolved symbol(s): RadioCog (cogs/vc.py:34:0)

pub use crate::core::vc::music::common::niconico_url_kind;

// UNIMPLEMENTED: project import `core.vc.voice_entry` has unresolved symbol(s): VOICE_ACTIONS_BY_GENRE, VOICE_GENRES, TTSCog, VoiceHub, VoicePanelView, VoiceTriggerCog (cogs/vc.py:42:0)

// UNIMPLEMENTED: project import `core.vc.globalvc.entry` has unresolved symbol(s): GlobalVCCog (cogs/vc.py:55:0)

pub use crate::core::vc::rec::entry::ensure_opus;
// UNIMPLEMENTED: project import `core.vc.rec.entry` has unresolved symbol(s): RecordingCog (cogs/vc.py:61:0)

// UNIMPLEMENTED: project import `core.vc.saito` has unresolved symbol(s): SaitoRelay (cogs/vc.py:67:0)

// UNIMPLEMENTED: project import `core.vc.transcription.entry` has unresolved symbol(s): TranscriptionCog (cogs/vc.py:73:0)

// UNIMPLEMENTED: project import `core.vc.transcription.buffer` has unresolved symbol(s): UserAudioBuffer (cogs/vc.py:74:0)

// UNIMPLEMENTED: project import `core.vc.voicechanger.entry` has unresolved symbol(s): VoiceChangerCog (cogs/vc.py:80:0)

// UNIMPLEMENTED: project import `core.vc.voicechanger.common` has unresolved symbol(s): CHUNK_BYTES, FRAME_SIZE (cogs/vc.py:81:0)

// UNIMPLEMENTED: project import `core.vc.voicechanger.shifter` has unresolved symbol(s): AdaptiveWSOLAPitchShifter (cogs/vc.py:82:0)

// UNIMPLEMENTED: project import `core.vc.voicechanger.source` has unresolved symbol(s): WaitAndConnectAudioSource (cogs/vc.py:83:0)

// UNIMPLEMENTED: project import `core.vc.karaoke.entry` has unresolved symbol(s): KaraokeCog (cogs/vc.py:89:0)

pub use crate::core::vc::karaoke::dsp::clean_text;
pub use crate::core::vc::karaoke::dsp::resample_48k_to_16k;

// project import `core.vc` resolved via crate::

// project import `core.vc` resolved via crate::

// project import `core.vc.globalvc` resolved via crate::

// project import `core.vc.karaoke` resolved via crate::

// project import `core.vc` resolved via crate::

// project import `core.vc.music` resolved via crate::

// project import `core.vc.rec` resolved via crate::

// project import `core.vc.transcription` resolved via crate::

// project import `core.vc.voicechanger` resolved via crate::

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (cogs/vc.py:120:0)

pub fn main() {
    let mut _FEATURE_SETUPS = (
        ("music", _music_entry.setup),
        ("voice", _voice_entry.setup),
        ("global_vc", _globalvc_entry.setup),
        ("rec", _rec_entry.setup),
        ("saito", _saito.setup),
        ("transcription", _transcription_entry.setup),
        ("voicechanger", _voicechanger_entry.setup),
        ("karaoke", _karaoke_entry.setup),
        ("radio", _radio.setup),
    );
}
