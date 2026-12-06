//! 表示モダン化 §4.1: 閲覧系の公開化（ランキング/キュー/チャート/開始通知）。
//!
//! - /game のランキングボタンは公開送信（wallet 直通 leaderboard と統一）
//! - 音楽キュー表示は公開送信
//! - 市場チャートは公開送信（保有量を含む市場パネル本体は本人のみ維持）
//! - /general の EXP ランキングは公開、EXP ステータスは本人のみ維持
//! - 対局の開始通知は公開、参加ACK 等の個別応答は ephemeral 維持
//!
//! ephemeral第2波（2026-11-06、ユーザー方針で上書き）: 既定は公開に反転。
//! EXP ステータス・参加/退出の成功ACK・ルートパネルも公開する。維持するのは
//! ゲームが壊れる秘密情報（手札・役職・各自のワード等）、認証・秘密情報、
//! 他人の個人情報、入力/権限エラー通知、panel_recovery の開き直しだけ。

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_visibility_public.py:15:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_visibility_public.py:16:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_visibility_public.py:17:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_visibility_public.py:19:0)

// UNIMPLEMENTED: function fake_interaction: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/tests/test_visibility_public.py:24:0)

// UNIMPLEMENTED: function find_button: parameter `view` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_visibility_public.py:44:0)

// UNIMPLEMENTED: class GameRankingVisibilityTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_visibility_public.py:53:0)

// UNIMPLEMENTED: class MusicQueueVisibilityTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_visibility_public.py:85:0)

// UNIMPLEMENTED: class MarketChartVisibilityTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_visibility_public.py:98:0)

// UNIMPLEMENTED: class GeneralRankingVisibilityTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_visibility_public.py:123:0)

// UNIMPLEMENTED: class GameStartNoticeSourceTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_visibility_public.py:155:0)

// UNIMPLEMENTED: class Wave2PublicSourceTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_visibility_public.py:196:0)

fn main() {
    let mut ROOT = pathlib::Path(__file__).resolve().parents[1];
    unittest::main();
}
