//! WebRTC VAD wrapper for Discord's 48 kHz stereo PCM voice packets.

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/vc/transcription/speech_vad.py:2:0)

// UNIMPLEMENTED: import numpy (/home/hatch/workspace/BOT-xlate-src/core/vc/transcription/speech_vad.py:4:0)

// UNIMPLEMENTED: import webrtcvad (/home/hatch/workspace/BOT-xlate-src/core/vc/transcription/speech_vad.py:5:0)

// UNIMPLEMENTED: import scipy.signal (/home/hatch/workspace/BOT-xlate-src/core/vc/transcription/speech_vad.py:6:0)

const SAMPLE_RATE: i64 = 16000;

const FRAME_MS: i64 = 20;

// UNIMPLEMENTED: class SpeechDetector: field `_vad` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/vc/transcription/speech_vad.py:13:0)

fn main() {
    let mut FRAME_BYTES = SAMPLE_RATE * FRAME_MS / 1000 * 2;
}
