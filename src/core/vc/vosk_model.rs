//! 文字起こし・カラオケで使う Vosk の音声認識モデルの確認。
//!
//! モデル（`model` フォルダ）が無いときは、VC に入る前にわかりやすく断るために使う。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/vc/vosk_model.py:5:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/core/vc/vosk_model.py:6:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/vc/vosk_model.py:8:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/vc/vosk_model.py:9:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut MODEL_MISSING_MESSAGE = format!("{}{}", FAILED, " 音声認識モデルが入っていません。Bot のフォルダに Vosk の日本語モデル（`model` フォルダ）を置いてから、もう一度試してください。");
    let mut VOSK_MISSING_MESSAGE = format!(
        "{}{}",
        FAILED, " 音声認識ライブラリ（vosk）が入っていません。"
    );
    let mut MODEL_LOAD_FAILED_MESSAGE = format!(
        "{}{}",
        FAILED, " 音声認識モデルを読み込めませんでした。`model` フォルダの中身を確認してください。"
    );
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/vc/vosk_model.py:21:0)
}
