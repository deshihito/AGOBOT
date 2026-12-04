//! ライブ PCM 注入の基盤（受信した音声を加工して同じ/別の接続へ流す）。
//! 元: core/vc/voice_media.py の共有ミキサー（add_audio_source）と
//!     voicechanger/source.py・globalvc/audio.py のライブソース群
//!
//! Python 版は VoiceClient に複数の AudioSource をぶら下げてミックスする
//! 共有ミキサーを持つ。Songbird には相当物が無いため、Rust 版は機能ごとに
//! 「SbirdRaw ライブ入力」のトラックを1本立て、`Call::play_input` で音楽と
//! 同時に鳴らす（Songbird のドライバがミックスする）。
//!
//! ライブ入力の中身は共有バッファ（48kHz ステレオ f32）で、受信基盤
//! （receive.rs）が相手・自分の音声を加工して積み、Songbird 側が
//! 20ms ずつ読み出す。バッファが空の間は無音を返す（ストリームは
//! 終わらない）。
//!
//! 既知の差分:
//! - Python 版ミキサーはソース単位の音量・遅延を細かく持つが、Rust 版は
//!   機能ごとのトラック分離で代替する。
//! - バッファ上限（約3秒）を超えた分は古いものから捨てる。

use std::collections::VecDeque;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::{Arc, Mutex};

use poise::serenity_prelude as serenity;
use serenity::GuildId;
use songbird::input::{AudioStream, Input, LiveInput};
use songbird::tracks::TrackHandle;
use symphonia::core::io::MediaSource;

use super::VcState;

/// ライブ入力のサンプルレート（Songbird の受信 PCM と同じ）。
pub const SAMPLE_RATE: u32 = 48_000;
/// ステレオ。
pub const CHANNELS: u32 = 2;
/// バッファ上限（サンプル数。約3秒分）。
const MAX_SAMPLES: usize = SAMPLE_RATE as usize * CHANNELS as usize * 3;

/// 共有サンプルバッファ（f32 インタリーブ）。
pub struct LiveSamples {
    queue: Mutex<VecDeque<f32>>,
}

impl LiveSamples {
    pub fn new() -> Self {
        Self {
            queue: Mutex::new(VecDeque::new()),
        }
    }

    /// i16 LE の PCM（48kHz ステレオ）を積む。
    pub fn push_i16_pcm(&self, pcm: &[u8]) {
        let mut queue = self.queue.lock().unwrap();
        for chunk in pcm.as_chunks::<2>().0 {
            let value = i16::from_le_bytes(*chunk) as f32 / 32_768.0;
            queue.push_back(value);
        }
        while queue.len() > MAX_SAMPLES {
            queue.pop_front();
        }
    }

    /// サンプルを取り出す（不足分は呼び出し側が無音で埋める）。
    fn drain(&self, out: &mut [f32]) -> usize {
        let mut queue = self.queue.lock().unwrap();
        let mut filled = 0;
        while filled < out.len() {
            match queue.pop_front() {
                Some(sample) => {
                    out[filled] = sample;
                    filled += 1;
                }
                None => break,
            }
        }
        filled
    }

    /// 積まれているサンプル数。
    pub fn len(&self) -> usize {
        self.queue.lock().unwrap().len()
    }

    /// 空かどうか。
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Default for LiveSamples {
    fn default() -> Self {
        Self::new()
    }
}

/// SbirdRaw 形式のライブ MediaSource（ヘッダ＋f32 PCM を無限に返す）。
pub struct LiveSource {
    samples: Arc<LiveSamples>,
    /// ヘッダ（16バイト）を返し終わったか。
    header_sent: bool,
    /// 生成済みバイトの残り。
    pending: Vec<u8>,
    pending_pos: usize,
}

impl LiveSource {
    pub fn new(samples: Arc<LiveSamples>) -> Self {
        Self {
            samples,
            header_sent: false,
            pending: Vec::new(),
            pending_pos: 0,
        }
    }

    fn header() -> Vec<u8> {
        let mut header = Vec::with_capacity(16);
        header.extend_from_slice(b"SbirdRaw");
        header.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
        header.extend_from_slice(&CHANNELS.to_le_bytes());
        header
    }

    /// 次のバイト列を用意する（サンプルが無ければ無音 20ms 分）。
    fn refill(&mut self) {
        // 20ms = 960 フレーム = 1920 サンプル。
        let mut frame = [0f32; 1920];
        self.samples.drain(&mut frame);
        let mut bytes = Vec::with_capacity(frame.len() * 4);
        for sample in frame {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        self.pending = bytes;
        self.pending_pos = 0;
    }
}

impl Read for LiveSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut written = 0;
        if !self.header_sent {
            let header = Self::header();
            let take = header.len().min(buf.len());
            buf[..take].copy_from_slice(&header[..take]);
            // ヘッダが入り切らない場合は残りを pending に回す。
            if take < header.len() {
                self.pending = header[take..].to_vec();
                self.pending_pos = 0;
            }
            self.header_sent = true;
            written += take;
        }
        while written < buf.len() {
            if self.pending_pos >= self.pending.len() {
                self.refill();
            }
            let available = self.pending.len() - self.pending_pos;
            let take = available.min(buf.len() - written);
            buf[written..written + take]
                .copy_from_slice(&self.pending[self.pending_pos..self.pending_pos + take]);
            self.pending_pos += take;
            written += take;
        }
        Ok(written)
    }
}

impl Seek for LiveSource {
    fn seek(&mut self, _pos: SeekFrom) -> io::Result<u64> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "live source is not seekable",
        ))
    }
}

impl MediaSource for LiveSource {
    fn is_seekable(&self) -> bool {
        false
    }

    fn byte_len(&self) -> Option<u64> {
        None
    }
}

/// ライブフィード（バッファ＋再生ハンドル）。
pub struct LiveFeed {
    pub samples: Arc<LiveSamples>,
    pub handle: TrackHandle,
}

/// 音声中継のタップ（送信元ギルドの受信音声を相手ギルドの
/// ライブフィードへ流す）。saito（ランダム通話）と globalvc が使う。
/// ミックスとジッタ吸収は logic::vc::globalvc::GlobalAudioSource。
pub struct RelayTap {
    /// 中継先ギルド。
    pub dest_guild: u64,
    /// 中継先のライブフィードのキー（"relay" / "gvc"）。
    pub dest_key: String,
    /// 話者ごとのバッファとミックス。
    pub mixer: Mutex<crate::logic::vc::globalvc::GlobalAudioSource>,
}

/// 機能キーでライブフィードを開始する。既にあればそのバッファを返す。
/// 戻り値: バッファ。接続が無い・開始できない場合は None。
pub async fn start_feed(
    ctx: &serenity::Context,
    state: &Arc<VcState>,
    guild_id: u64,
    key: &str,
) -> Option<Arc<LiveSamples>> {
    {
        let feeds = state.live_feeds.lock().unwrap();
        if let Some(feed) = feeds.get(&(guild_id, key.to_string())) {
            return Some(feed.samples.clone());
        }
    }
    let manager = super::songbird(ctx).await?;
    let call = manager.get(GuildId::new(guild_id))?;
    let samples = Arc::new(LiveSamples::new());
    let source = LiveSource::new(samples.clone());
    let input: Input = Input::Live(
        LiveInput::Raw(AudioStream {
            input: Box::new(source),
            hint: None,
        }),
        None,
    );
    let handle = {
        let mut handler = call.lock().await;
        handler.play_input(input)
    };
    state.live_feeds.lock().unwrap().insert(
        (guild_id, key.to_string()),
        LiveFeed {
            samples: samples.clone(),
            handle,
        },
    );
    Some(samples)
}

/// ライブフィードを止める。
pub fn stop_feed(state: &Arc<VcState>, guild_id: u64, key: &str) {
    if let Some(feed) = state
        .live_feeds
        .lock()
        .unwrap()
        .remove(&(guild_id, key.to_string()))
    {
        let _ = feed.handle.stop();
    }
}

/// ライブフィードのバッファを取り出す（開始していなければ None）。
pub fn feed_samples(state: &VcState, guild_id: u64, key: &str) -> Option<Arc<LiveSamples>> {
    state
        .live_feeds
        .lock()
        .unwrap()
        .get(&(guild_id, key.to_string()))
        .map(|feed| feed.samples.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_source_starts_with_sbirdraw_header() {
        let samples = Arc::new(LiveSamples::new());
        let mut source = LiveSource::new(samples);
        let mut buf = [0u8; 16];
        assert_eq!(source.read(&mut buf).unwrap(), 16);
        assert_eq!(&buf[..8], b"SbirdRaw");
        assert_eq!(u32::from_le_bytes(buf[8..12].try_into().unwrap()), 48_000);
        assert_eq!(u32::from_le_bytes(buf[12..16].try_into().unwrap()), 2);
    }

    #[test]
    fn live_source_returns_silence_when_empty_and_data_when_fed() {
        let samples = Arc::new(LiveSamples::new());
        samples.push_i16_pcm(&16_384i16.to_le_bytes());
        samples.push_i16_pcm(&(-16_384i16).to_le_bytes());
        let mut source = LiveSource::new(samples.clone());
        let mut buf = vec![0u8; 16 + 8];
        assert_eq!(source.read(&mut buf).unwrap(), 24);
        // 先頭2サンプルは積んだ値、残りは無音。
        let first = f32::from_le_bytes(buf[16..20].try_into().unwrap());
        let second = f32::from_le_bytes(buf[20..24].try_into().unwrap());
        assert!((first - 0.5).abs() < 0.001);
        assert!((second + 0.5).abs() < 0.001);
        // 読み続けても EOF にならない。
        let mut more = vec![0u8; 8192];
        assert_eq!(source.read(&mut more).unwrap(), 8192);
    }

    #[test]
    fn live_samples_cap_drops_oldest() {
        let samples = LiveSamples::new();
        let pcm = vec![0u8; MAX_SAMPLES * 2 + 8];
        samples.push_i16_pcm(&pcm);
        assert!(samples.len() <= MAX_SAMPLES);
    }
}
