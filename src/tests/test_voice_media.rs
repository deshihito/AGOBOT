// UNIMPLEMENTED: import `array` has no Rust mapping (tests/test_voice_media.py:1:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_voice_media.py:2:0)

pub use crate::core::vc::voice_media::_mix_frames;
pub use crate::core::vc::voice_media::FRAME_BYTES;
// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): SharedAudioSource, SharedReceiveSink, add_audio_source, remove_audio_source (tests/test_voice_media.py:4:0)

// UNIMPLEMENTED: class FakeSource: field `frames` has no usable type annotation (from the __init__ parameter) (tests/test_voice_media.py:10:0)

// UNIMPLEMENTED: class FakeVoiceClient: field `source` has no usable type annotation (from the __init__ parameter) (tests/test_voice_media.py:25:0)

// UNIMPLEMENTED: class FakeReceiveSink: field `packets` has no usable type annotation (from the __init__ parameter) (tests/test_voice_media.py:40:0)

// UNIMPLEMENTED: function `pcm` has unannotated parameter(s): value (tests/test_voice_media.py:55:0)

// UNIMPLEMENTED: class SharedAudioSourceTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_voice_media.py:60:0)

pub fn main() {
    unittest.main();
}
