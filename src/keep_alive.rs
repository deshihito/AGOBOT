//! Botの稼働確認と、Webから呼び出す内部API。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:2:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:4:0)

// UNIMPLEMENTED: import concurrent.futures (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:6:0)

// UNIMPLEMENTED: import hashlib (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:7:0)

// UNIMPLEMENTED: import hmac (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:8:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:10:0)

// UNIMPLEMENTED: import secrets (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:13:0)

// UNIMPLEMENTED: import shutil (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:14:0)

// UNIMPLEMENTED: import subprocess (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:15:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:16:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:17:0)

// UNIMPLEMENTED: import threading (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:19:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:20:0)

// UNIMPLEMENTED: import yt_dlp (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:22:0)

// UNIMPLEMENTED: import requests (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:23:0)

// UNIMPLEMENTED: import flask (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:24:0)

// UNIMPLEMENTED: import core.general.ai (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:26:0)

fn __data__used_nonces() -> &'static HashMap<String, f64> {
    static DATA: std::sync::OnceLock<HashMap<String, f64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

fn __data__hls_last_access() -> &'static HashMap<String, f64> {
    static DATA: std::sync::OnceLock<HashMap<String, f64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

fn __data__video_status() -> &'static HashMap<String, String> {
    static DATA: std::sync::OnceLock<HashMap<String, String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

fn __data__video_errors() -> &'static HashMap<String, (f64, String)> {
    static DATA: std::sync::OnceLock<HashMap<String, (f64, String)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::new())
}

const _next_nonce_cleanup: f64 = 0.0;

const _WINDOW_SECONDS: i64 = 60;

const _MAX_REQUESTS_PER_WINDOW: i64 = 8;

const _ACTIVITY_MAX_REQUESTS_PER_WINDOW: i64 = 45;

const _SIGNATURE_TTL_SECONDS: i64 = 60;

const _HLS_ERROR_COOLDOWN_SECONDS: i64 = 20;

const _WORKER_RETRY_AFTER_SECONDS: i64 = 30;

const _worker_down_until: f64 = 0.0;

const _HLS_MANIFEST_WAIT_SECONDS: i64 = 25;

fn _media_worker_configured() -> bool {
    bool(os::getenv("ACTIVITY_MEDIA_WORKER_URL") && os::getenv("ACTIVITY_MEDIA_WORKER_SECRET"))
}

// UNIMPLEMENTED: function _proxy_activity_hls_to_worker: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:63:0)

// UNIMPLEMENTED: decorator @app.route('/') (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:128:0)
fn home() -> String {
    "alive".to_string()
}

fn configure_coder(bot: Any) {
    // UNIMPLEMENTED: statement Global is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:133:4)
    let mut _bot = bot;
}

fn _authorized(expected_path: String) -> bool {
    if request.method != "POST" || request.path != expected_path {
        return false;
    }
    let mut secret = os::getenv("CODER_SERVICE_SHARED_SECRET", "");
    let mut timestamp = request.headers.get("X-AGO-Coder-Timestamp", "");
    let mut nonce = request.headers.get("X-AGO-Coder-Nonce", "");
    let mut signature = request.headers.get("X-AGO-Coder-Signature", "");
    if !secret || !timestamp || !re::fullmatch("[0-9a-f]{48}", nonce) || !signature {
        return false;
    }
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:146:4)
    let mut signed_at = (timestamp as i64);
    if (time::time() - signed_at.abs()) > _SIGNATURE_TTL_SECONDS {
        return false;
    }
    let mut body_hash = hashlib::sha256(request.get_data()).hexdigest();
    let mut signed_payload = format!(
        "POST
{}
{}
{}
{}",
        expected_path, timestamp, nonce, body_hash
    )
    .encode();
    let mut expected = hmac::new(secret.encode(), signed_payload, hashlib.sha256).hexdigest();
    if !secrets::compare_digest(signature, expected) {
        return false;
    }
    // UNIMPLEMENTED: statement Global is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:159:4)
    let mut now = time::monotonic();
    _nonce_lock;
    if now >= _next_nonce_cleanup {
        for (used_nonce, expires_at) in list(__data__used_nonces().iter()) {
            if expires_at <= now {
                // UNIMPLEMENTED: statement Delete is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:165:20)
            }
        }
        let mut _next_nonce_cleanup = now + 10;
    }
    if __data__used_nonces().contains_key(&nonce) {
        return false;
    }
    __data__used_nonces().insert(nonce, now + _SIGNATURE_TTL_SECONDS);
    true
}

fn _within_rate_limit(user_id: String) -> bool {
    let mut now = time::monotonic();
    let mut requests = _recent_requests[(user_id) as usize];
    while requests && now - requests[0] >= _WINDOW_SECONDS {
        requests::popleft();
    }
    if (requests.len() as i64) >= _MAX_REQUESTS_PER_WINDOW {
        return false;
    }
    requests::append(now);
    true
}

fn _within_activity_rate_limit(user_id: String, guild_id: String, channel_id: String) -> bool {
    let mut now = time::monotonic();
    let mut key = (user_id, guild_id, channel_id);
    _activity_rate_lock;
    let mut requests = _activity_requests[(key) as usize];
    while requests && now - requests[0] >= _WINDOW_SECONDS {
        requests::popleft();
    }
    if (requests.len() as i64) >= _ACTIVITY_MAX_REQUESTS_PER_WINDOW {
        return false;
    }
    requests::append(now);
    true
}

// UNIMPLEMENTED: class _HlsFailed: inheritance from RuntimeError is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:229:0)

// UNIMPLEMENTED: function _pick_video_source: parameter `info` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:233:0)

fn _run_ffmpeg_task(video_id: String, directory: Path, manifest: Path) {
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:252:4)
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:253:4)
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:254:4)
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
    _video_lock;
    _hls_processes[(video_id) as usize] = process;
    // UNIMPLEMENTED: function read_ffmpeg_errors: parameter `proc` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:298:8)
    Thread().start();
    let mut deadline = time::monotonic() + _HLS_MANIFEST_WAIT_SECONDS;
    while !manifest.exists() && process.poll() == () && time::monotonic() < deadline {
        time::sleep(0.25);
    }
    if !manifest.exists() {
        if process.poll() == () {
            process.terminate();
            // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:316:16)
            panic!("raise");
        }
        time::sleep(0.2);
        let mut reason = stderr_tail.join(" / ") || format!("exit code {}", process.returncode);
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:319:12)
        panic!("raise");
    }
    _video_lock;
    __data__video_status().insert(video_id, "ready");
}

fn _prepare_activity_hls(video_id: String) -> Option<Path> {
    "生成済みならディレクトリを返す。生成中なら None。失敗なら _HlsFailed。";
    _HLS_CACHE_DIR.mkdir();
    let mut directory = _HLS_CACHE_DIR / video_id;
    _video_locks[(video_id) as usize];
    __data__hls_last_access().insert(video_id, time::time());
    let mut manifest = directory / "index.m3u8";
    _video_lock;
    let mut status = __data__video_status().get(&video_id).cloned();
    let mut process = _hls_processes.get(video_id);
    if status == "error" {
        (failed_at, detail) = __data__video_errors()
            .get(&video_id)
            .cloned()
            .unwrap_or((0.0, "unknown error"));
        if time::monotonic() - failed_at < _HLS_ERROR_COOLDOWN_SECONDS {
            // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:352:20)
            panic!("raise");
        }
        __data__video_status().pop(video_id, ());
        __data__video_errors().pop(video_id, ());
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
        __data__video_status().pop(video_id, ());
        _hls_processes.pop(video_id, ());
        status = ();
    }
    if status == () {
        directory.mkdir();
        for old in directory.iterdir() {
            old.unlink();
        }
        __data__video_status().insert(video_id, "processing");
        Thread().start();
        return None;
    }
    return None;
}

// UNIMPLEMENTED: decorator @app.post('/internal/coder/run') (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:386:0)
// UNIMPLEMENTED: function run_coder: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:386:0)

// UNIMPLEMENTED: decorator @app.post('/internal/activity/music-state') (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:417:0)
// UNIMPLEMENTED: function activity_music_state: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:417:0)

// UNIMPLEMENTED: decorator @app.post('/internal/activity/music-video') (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:454:0)
// UNIMPLEMENTED: function activity_music_video: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:454:0)

fn _hls_cleanup_worker() {
    while true {
        time::sleep(60);
        let mut now = time::time();
        _video_lock;
        for (vid, proc) in list(_hls_processes.items()) {
            if now - __data__hls_last_access().get(&vid).cloned().unwrap_or(0)
                <= _HLS_CACHE_TTL_SECONDS
            {
                continue;
            }
            if proc.poll() == () {
                proc.terminate();
            }
            _hls_processes.pop(vid, ());
            __data__video_status().pop(vid, ());
            __data__video_errors().pop(vid, ());
        }
        if _HLS_CACHE_DIR.exists() {
            for d in _HLS_CACHE_DIR.iterdir() {
                if d.is_dir() {
                    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:552:20)
                    if now - d.stat().st_mtime > _HLS_CACHE_TTL_SECONDS {
                        shutil::rmtree(d);
                    }
                }
            }
        }
    }
}

fn run() {
    Thread().start();
    app.run();
}

fn keep_alive() {
    Thread().start();
}

fn main() {
    let mut app = Flask("");
    app.config["MAX_CONTENT_LENGTH"] = 16 * 1024;
    let mut logger = logging::getLogger(__name__);
    let mut _bot: Option<Any> = None;
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:32:0)
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:33:0)
    let mut _nonce_lock = Lock();
    let mut _activity_rate_lock = Lock();
    let mut _video_lock = Lock();
    let mut _video_locks: HashMap<String, Lock> = defaultdict(Lock);
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:41:0)
    let mut _HLS_CACHE_TTL_SECONDS = 15 * 60;
    let mut _HLS_CACHE_DIR = std::path::PathBuf::from(os::getenv(
        "ACTIVITY_VIDEO_CACHE_DIR",
        tempfile::gettempdir(),
    ))
    .join("agobot-activity-hls");
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/keep_alive.py:198:0)
}
