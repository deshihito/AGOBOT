// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/main.py:2:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/main.py:3:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/main.py:5:0)

// UNIMPLEMENTED: import traceback (/home/hatch/workspace/BOT-xlate-src/main.py:6:0)

// UNIMPLEMENTED: import config (/home/hatch/workspace/BOT-xlate-src/main.py:7:0)

// UNIMPLEMENTED: import defining (/home/hatch/workspace/BOT-xlate-src/main.py:8:0)

// UNIMPLEMENTED: import keep_alive (/home/hatch/workspace/BOT-xlate-src/main.py:9:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/main.py:10:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/main.py:11:0)

const NOTIFY_CHANNEL_ID: i64 = 1513038883787505764;

const GAME_RESTORE_COG_IDS: &[(&str, &str)] = &[
    ("Shogi", "shogi"),
    ("Chess", "chess"),
    ("Othello", "othello"),
    ("Daifugo", "daifugo"),
    ("Babanuki", "babanuki"),
    ("Shinkei", "shinkei"),
    ("OdaiShiritori", "shiritori"),
    ("Uno", "uno"),
    ("Wordle", "wordle"),
    ("Gomoku", "gomoku"),
    ("Connect4", "connect4"),
    ("JinrouCog", "jinrou"),
    ("TrpgCog", "trpg"),
];

const VC_FEATURE_COG_NAMES: &[(&str, &str)] = &[
    ("TranscriptionCog", "transcribe"),
    ("RecordingCog", "record"),
    ("KaraokeCog", "karaoke"),
    ("VoiceChangerCog", "changer"),
];

// UNIMPLEMENTED: class LogBuffer: inheritance from logging.Handler is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/main.py:48:0)

// UNIMPLEMENTED: class MyBot: inheritance from commands.Bot is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/main.py:57:0)

fn main() {
    let mut db_api = config.db_api;
    if db_api == () {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/main.py:17:4)
        panic!("raise");
    }
    let mut bot = MyBot::new();
    bot.db_api = db_api;
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/main.py:221:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/main.py:242:0)
    let mut log_buffer = LogBuffer::new();
    log_buffer.setFormatter(logging::Formatter(
        "[%(levelname)s] %(asctime)s | %(message)s",
        "%H:%M:%S",
    ));
    let mut logger = logging::getLogger();
    logger.setLevel(logging.WARNING);
    logger.addHandler(log_buffer);
    logging::getLogger(__name__).setLevel(logging.INFO);
    bot.log_buffer = log_buffer;
    configure_coder(bot);
    keep_alive();
    println!("{}", "DEBUG: Keep-alive server initiated.");
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/main.py:273:4)
    bot.run(config.TOKEN);
}
