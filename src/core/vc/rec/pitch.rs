// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:1:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:2:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:3:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:4:0)

// UNIMPLEMENTED: import subprocess (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:6:0)

// UNIMPLEMENTED: import threading (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:7:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:8:0)

// UNIMPLEMENTED: import wave (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:9:0)

// UNIMPLEMENTED: import ctypes.util (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:10:0)

// UNIMPLEMENTED: import math (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:11:0)

// UNIMPLEMENTED: import numpy (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:12:0)

// UNIMPLEMENTED: import scipy.signal (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:13:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:15:0)

// UNIMPLEMENTED: import discord.opus (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:16:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:17:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:18:0)

// UNIMPLEMENTED: import core.support.legacy (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:19:0)

// UNIMPLEMENTED: import core.vc (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:20:0)

// UNIMPLEMENTED: import core.vc.voice_session (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:21:0)

// UNIMPLEMENTED: import core.vc.voice_recv_patch (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:22:0)

// UNIMPLEMENTED: import core.support.messages (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:23:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:24:0)

// UNIMPLEMENTED: import core.vc.rec.common (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:26:0)

// UNIMPLEMENTED: import core.vc.rec.common (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:27:0)

// UNIMPLEMENTED: import core.vc.rec.sink (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:28:0)

// UNIMPLEMENTED: import core.support.panel_v2 (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:29:0)

fn midi_to_freq(midi_num: i64) -> f64 {
    440.0 * (2.0).pow(((midi_num - 69 as f64) / 12.0 as f64) as u32)
}

fn freq_to_notes(freq: f64) -> Option<(String, String, i64)> {
    if freq < 27.5 || freq > 4186.0 {
        return None;
    }
    let mut midi_num = (round(69 + 12 * math::log2(freq / 440.0)) as i64);
    let mut idx = midi_num % 12;
    let mut octave = midi_num / 12 - 1;
    Some((
        format!(
            "{}{}",
            NOTE_NAMES_SHARP[(idx) as usize],
            (octave.to_string())
        ),
        format!(
            "{}{}",
            NOTE_NAMES_FLAT[(idx) as usize],
            (octave.to_string())
        ),
        midi_num,
    ))
}

fn analyze_pitch_layers(pcm_bytes: Vec<u8>, top_k: i64) -> Vec<(String, String, i64)> {
    "PCMから複数音階（和音・倍音層）を検出";
    if (pcm_bytes.len() as i64) < 3840 {
        return vec![];
    }
    let mut audio_data = np.frombuffer(pcm_bytes).astype(np.float32);
    let mut mono = audio_data[unimplemented!()];
    let mut windowed = mono * np.hamming((mono.len() as i64));
    let mut fft_spectrum = np.abs(np.fft.rfft(windowed));
    let mut freqs = np.fft.rfftfreq((mono.len() as i64));
    let mut max_val = np.max(fft_spectrum);
    if max_val < 500 {
        return vec![];
    }
    (peaks, _) = find_peaks(fft_spectrum);
    if (peaks.len() as i64) == 0 {
        return vec![];
    }
    let mut sorted_peaks = sorted(peaks)[unimplemented!()];
    (results, seen_midi) = (vec![], set());
    for p in sorted_peaks {
        let mut res = freq_to_notes(freqs[(p) as usize]);
        if res && !seen_midi.contains(&res[2]) {
            seen_midi.add(res[2]);
            results.push(res);
        }
    }
    results
}

fn format_notes(detected: Vec<(String, String, i64)>) -> Vec<String> {
    "analyze_pitch_layers の結果を「C♯4/D♭4」のような表記にする（同じなら片方だけ）。";
    detected
        .iter()
        .map(|(sharp, flat, _midi)| {
            if sharp == flat {
                sharp
            } else {
                format!("{}/{}", sharp, flat)
            }
        })
        .collect()
}

struct PitchMixin {}

impl PitchMixin {
    // UNIMPLEMENTED: async methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/vc/rec/pitch.py:83:4)
}

fn main() {
    let mut logger = logging::getLogger("cogs.sio_rec");
}
