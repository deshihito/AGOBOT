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

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:24:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:26:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:27:0)

// UNIMPLEMENTED: import core.vc.music.entry (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:33:0)

// UNIMPLEMENTED: import core.vc.radio (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:34:0)

// UNIMPLEMENTED: import core.vc.music.common (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:35:0)

// UNIMPLEMENTED: import core.vc.voice_entry (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:42:0)

// UNIMPLEMENTED: import core.vc.globalvc.entry (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:55:0)

// UNIMPLEMENTED: import core.vc.rec.entry (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:61:0)

// UNIMPLEMENTED: import core.vc.saito (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:67:0)

// UNIMPLEMENTED: import core.vc.transcription.entry (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:73:0)

// UNIMPLEMENTED: import core.vc.transcription.buffer (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:74:0)

// UNIMPLEMENTED: import core.vc.voicechanger.entry (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:80:0)

// UNIMPLEMENTED: import core.vc.voicechanger.common (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:81:0)

// UNIMPLEMENTED: import core.vc.voicechanger.shifter (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:82:0)

// UNIMPLEMENTED: import core.vc.voicechanger.source (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:83:0)

// UNIMPLEMENTED: import core.vc.karaoke.entry (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:89:0)

// UNIMPLEMENTED: import core.vc.karaoke.dsp (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:90:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:97:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:98:0)

// UNIMPLEMENTED: import core.vc.globalvc (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:99:0)

// UNIMPLEMENTED: import core.vc.karaoke (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:100:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:101:0)

// UNIMPLEMENTED: import core.vc.music (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:102:0)

// UNIMPLEMENTED: import core.vc.rec (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:103:0)

// UNIMPLEMENTED: import core.vc.transcription (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:104:0)

// UNIMPLEMENTED: import core.vc.voicechanger (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:105:0)

fn main() {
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
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/cogs/vc.py:120:0)
}
