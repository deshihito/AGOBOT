//! Standalone Activity HLS media worker.
//!
//! The Discord bot keeps ownership of Voice state and authorization. This process
//! owns only yt-dlp/FFmpeg work and HLS segment delivery, so CPU-heavy video work
//! cannot block the bot event loop or its keep-alive HTTP server.

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:7:0)

// UNIMPLEMENTED: import hashlib (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:9:0)

// UNIMPLEMENTED: import hmac (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:10:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:11:0)

// UNIMPLEMENTED: import secrets (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:14:0)

// UNIMPLEMENTED: import shutil (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:15:0)

// UNIMPLEMENTED: import subprocess (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:16:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:17:0)

// UNIMPLEMENTED: import threading (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:18:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:19:0)

// UNIMPLEMENTED: import yt_dlp (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:23:0)

// UNIMPLEMENTED: import flask (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:24:0)

const SIGNATURE_TTL_SECONDS: i64 = 60;

const ERROR_COOLDOWN_SECONDS: i64 = 20;

const MANIFEST_WAIT_SECONDS: i64 = 25;

fn __data__status() -> &'static HashMap<String, String> {
    static DATA: std::sync::OnceLock<HashMap<String, String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

fn __data__last_access() -> &'static HashMap<String, f64> {
    static DATA: std::sync::OnceLock<HashMap<String, f64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

fn __data__used_nonces() -> &'static HashMap<String, f64> {
    static DATA: std::sync::OnceLock<HashMap<String, f64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

fn __data__errors() -> &'static HashMap<String, (f64, String)> {
    static DATA: std::sync::OnceLock<HashMap<String, (f64, String)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

// UNIMPLEMENTED: class HlsFailed: inheritance from RuntimeError is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:48:0)

// UNIMPLEMENTED: function _pick_video_source: parameter `info` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:52:0)

// UNIMPLEMENTED: function _video_lock: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:70:0)

fn _authorized() -> bool {
    if request.method != "POST" || request.path != "/v1/hls" {
        return false;
    }
    if !SECRET {
        return false;
    }
    let mut timestamp = request.headers.get("X-AGO-Media-Timestamp", "");
    let mut nonce = request.headers.get("X-AGO-Media-Nonce", "");
    let mut signature = request.headers.get("X-AGO-Media-Signature", "");
    if !re::fullmatch("\\d{10,20}", timestamp) || !re::fullmatch("[0-9a-f]{48}", nonce) {
        return false;
    }
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:85:4)
    if (time::time() - (timestamp as i64).abs()) > SIGNATURE_TTL_SECONDS {
        return false;
    }
    let mut body_hash = hashlib::sha256(request.get_data()).hexdigest();
    let mut signed = format!(
        "POST
/v1/hls
{}
{}
{}",
        timestamp, nonce, body_hash
    )
    .encode();
    let mut expected = hmac::new(SECRET.encode(), signed, hashlib.sha256).hexdigest();
    if !hmac::compare_digest(signature, expected) {
        return false;
    }
    let mut now = time::monotonic();
    _state_lock;
    for (old, expires) in list(__data__used_nonces().iter()) {
        if expires <= now {
            // UNIMPLEMENTED: statement Delete is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:99:16)
        }
    }
    if __data__used_nonces().contains_key(&nonce) {
        return false;
    }
    __data__used_nonces().insert(nonce, now + SIGNATURE_TTL_SECONDS);
    true
}

fn _run_ffmpeg(video_id: String, directory: Path, manifest: Path) {
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:107:4)
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:108:4)
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:109:4)
    let mut options = HashMap::from([
        ("format", "bestvideo[height<=720]/best[height<=720]/best"),
        ("noplaylist", true),
        ("quiet", true),
        ("no_warnings", true),
        ("socket_timeout", 10),
    ]);
    let mut ydl = yt_dlp::YoutubeDL(options);
    let mut info = ydl.extract_info(format!("https://www.youtube.com/watch?v={}", video_id));
    (stream_url, headers) = _pick_video_source(info);
    let mut header_value = headers
        .items()
        .iter()
        .map(|(key, value)| {
            format!(
                "{}: {}
",
                key, value
            )
        })
        .collect()
        .join("");
    let mut command = vec!["ffmpeg", "-hide_banner", "-loglevel", "error"];
    if header_value {
        command += vec!["-headers", header_value];
    }
    command += vec![
        "-re",
        "-i",
        stream_url,
        "-map",
        "0:v:0",
        "-an",
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-tune",
        "zerolatency",
        "-r",
        "24",
        "-pix_fmt",
        "yuv420p",
        "-g",
        "48",
        "-keyint_min",
        "48",
        "-sc_threshold",
        "0",
        "-force_key_frames",
        "expr:gte(t,n_forced*2)",
        "-f",
        "hls",
        "-hls_time",
        "2",
        "-hls_list_size",
        "0",
        "-hls_flags",
        "independent_segments",
        "-hls_segment_filename",
        (directory / "seg-%06d.ts".to_string()),
        (manifest.to_string()),
    ];
    let mut process = subprocess::Popen(command);
    _state_lock;
    _processes[(video_id) as usize] = process;
    // UNIMPLEMENTED: function drain_errors: parameter `proc` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:146:8)
    threading::Thread().start();
    let mut deadline = time::monotonic() + MANIFEST_WAIT_SECONDS;
    while !manifest.exists() && process.poll() == () && time::monotonic() < deadline {
        time::sleep(0.25);
    }
    if !manifest.exists() {
        if process.poll() == () {
            process.terminate();
            // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:163:16)
            panic!("raise");
        }
        time::sleep(0.2);
        let mut reason = stderr_tail.join(" / ") || format!("exit code {}", process.returncode);
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:166:12)
        panic!("raise");
    }
    _state_lock;
    __data__status().insert(video_id, "ready");
}

fn _prepare(video_id: String) -> Option<Path> {
    "生成済みならディレクトリを返す。生成中なら None。失敗なら HlsFailed。";
    CACHE_DIR.mkdir();
    let mut directory = CACHE_DIR / video_id;
    let mut manifest = directory / "index.m3u8";
    _video_lock(video_id);
    __data__last_access().insert(video_id, time::time());
    _state_lock;
    let mut status = __data__status().get(&video_id).cloned();
    let mut process = _processes.get(video_id);
    if status == "error" {
        (failed_at, detail) = __data__errors()
            .get(&video_id)
            .cloned()
            .unwrap_or((0.0, "unknown error"));
        if time::monotonic() - failed_at < ERROR_COOLDOWN_SECONDS {
            // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:194:20)
            panic!("raise");
        }
        __data__status().pop(video_id, ());
        __data__errors().pop(video_id, ());
        status = ();
    }
    if status == "ready" && process != () && manifest.exists() {
        let mut code = process.poll();
        if code == () {
            return Some(directory);
        }
        if code == 0 && time::time() - manifest.stat().st_mtime < 60 {
            return Some(directory);
        }
    }
    if status == "ready" {
        if process != () && process.poll() == () {
            process.terminate();
        }
        __data__status().pop(video_id, ());
        _processes.pop(video_id, ());
        status = ();
    }
    if status == () {
        directory.mkdir();
        for old in directory.iterdir() {
            old.unlink();
        }
        __data__status().insert(video_id, "processing");
        threading::Thread().start();
    }
    None
}

// UNIMPLEMENTED: decorator @app.post('/v1/hls') (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:225:0)
// UNIMPLEMENTED: function hls_asset: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:225:0)

fn _cleanup_worker() {
    while true {
        time::sleep(60);
        let mut now = time::time();
        _state_lock;
        for (video_id, process) in list(_processes.items()) {
            if now - __data__last_access().get(&video_id).cloned().unwrap_or(0) <= CACHE_TTL_SECONDS
            {
                continue;
            }
            if process.poll() == () {
                process.terminate();
            }
            _processes.pop(video_id, ());
            __data__status().pop(video_id, ());
            __data__errors().pop(video_id, ());
        }
        if CACHE_DIR.exists() {
            for directory in CACHE_DIR.iterdir() {
                // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:277:16)
                if directory.is_dir() && now - directory.stat().st_mtime > CACHE_TTL_SECONDS {
                    shutil::rmtree(directory);
                }
            }
        }
    }
}

fn main() {
    let mut app = Flask(__name__);
    app.config["MAX_CONTENT_LENGTH"] = 16 * 1024;
    let mut logger = logging::getLogger(__name__);
    let mut SECRET = os::getenv("ACTIVITY_MEDIA_WORKER_SECRET", "");
    let mut CACHE_DIR = std::path::PathBuf::from(os::getenv(
        "ACTIVITY_MEDIA_CACHE_DIR",
        tempfile::gettempdir(),
    ))
    .join("agobot-activity-hls");
    let mut CACHE_TTL_SECONDS =
        (os::getenv("ACTIVITY_MEDIA_CACHE_TTL_SECONDS", (15 * 60.to_string())) as i64);
    let mut VIDEO_ID = re::compile("^[A-Za-z0-9_-]{11}$");
    let mut ASSET = re::compile("^(?:index\\.m3u8|seg-\\d{6}\\.ts)$");
    let mut _state_lock = threading::RLock();
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:40:0)
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/activity_media_worker.py:41:0)
    logging::basicConfig();
    threading::Thread().start();
    app.run();
}
