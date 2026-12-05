# PORTING.md — 移植台帳

元: deshihito/BOT main `0b5528a`（Python 548ファイル / 131,359行 → 機能184件 / 126,545行＋共通基盤19件）。
難易度は棚卸しレポート（機械走査＋上位手動補正）に基づく。状態: ✅完了 / 🔶ロジックのみ完了（Discord配線待ち） / ⬜未着手

## Tier S（10件）

| 状態 | 機能 | 行数 | 主な難所 |
|---|---|---:|---|
| ✅ | vc/music | 5,560 | リアルタイム音声処理(Discord音声/Opus/DSP)。Serenityの音声はSongbird前提で構造が別物、AIプロバイダ連携、DB/ファイル永続化、画像描画(Pillow)、ランダム/ゲームロジック、外部プロセス起動、音声/Opus/FFmpeg連携、大規模(5560行)、View多(110) |
| ✅ | vc/globalvc | 2,566 | リアルタイム音声処理(Discord音声/Opus/DSP)。Serenityの音声はSongbird前提で構造が別物、画像描画(Pillow)、音声/Opus/FFmpeg連携、大規模(2566行)、View多(34) |
| ✅ | vc/rec | 1,296 | リアルタイム音声処理(Discord音声/Opus/DSP)。Serenityの音声はSongbird前提で構造が別物、DB/ファイル永続化、画像描画(Pillow)、外部プロセス起動、音声/Opus/FFmpeg連携 |
| ✅ | vc/transcription | 964 | リアルタイム音声処理(Discord音声/Opus/DSP)。Serenityの音声はSongbird前提で構造が別物、AIプロバイダ連携、DB/ファイル永続化、画像描画(Pillow)、外部API/フィード、音声/Opus/FFmpeg連携 |
| ✅ | vc/voicechanger | 789 | リアルタイム音声処理(Discord音声/Opus/DSP)。Serenityの音声はSongbird前提で構造が別物、画像描画(Pillow)、音声/Opus/FFmpeg連携 |
| ✅ | vc/tts | 619 | リアルタイム音声処理(Discord音声/Opus/DSP)。Serenityの音声はSongbird前提で構造が別物、AIプロバイダ連携、DB/ファイル永続化、外部API/フィード、外部プロセス起動、音声/Opus/FFmpeg連携 |
| ✅ | vc/karaoke | 611 | リアルタイム音声処理(Discord音声/Opus/DSP)。Serenityの音声はSongbird前提で構造が別物、画像描画(Pillow)、外部API/フィード、音声/Opus/FFmpeg連携 |
| ✅ | vc/voice_session | 509 | リアルタイム音声処理(Discord音声/Opus/DSP)。Serenityの音声はSongbird前提で構造が別物、音声/Opus/FFmpeg連携 |
| ✅ | vc/trigger | 488 | リアルタイム音声処理(Discord音声/Opus/DSP)。Serenityの音声はSongbird前提で構造が別物、DB/ファイル永続化、画像描画(Pillow)、外部API/フィード、外部プロセス起動、音声/Opus/FFmpeg連携、View多(30) |
| ✅ | vc/radio | 449 | リアルタイム音声処理(Discord音声/Opus/DSP)。Serenityの音声はSongbird前提で構造が別物、音声/Opus/FFmpeg連携 |

## Tier A（6件）

| 状態 | 機能 | 行数 | 主な難所 |
|---|---|---:|---|
| ✅ | support/server_assist | 10,653 | AIプロバイダ連携、画像描画(Pillow)、ランダム/ゲームロジック、外部API/フィード、大規模(10653行)、View多(434) |
| ✅ | game/hub | 7,042 | DB/ファイル永続化、画像描画(Pillow)、ランダム/ゲームロジック、外部API/フィード、大規模(7042行)、View多(84) |
| ✅ | general/miq | 4,664 | DB/ファイル永続化、画像描画(Pillow)、ランダム/ゲームロジック、大規模(4664行)、View多(40) |
| ✅ | game/jinrou | 3,796 | AIプロバイダ連携、DB/ファイル永続化、ランダム/ゲームロジック、大規模(3796行)、View多(84) |
| ✅ | game/gambling | 3,177 | DB/ファイル永続化、画像描画(Pillow)、ランダム/ゲームロジック、大規模(3177行)、View多(80) |
| ✅ | general/ai | 3,090 | AIプロバイダ連携、スクレイピング/HTML解析、DB/ファイル永続化、画像描画(Pillow)、外部API/フィード、外部プロセス起動、音声/Opus/FFmpeg連携、大規模(3090行) |

## Tier B（10件）

| 状態 | 機能 | 行数 | 主な難所 |
|---|---|---:|---|
| ✅ | general/circulation | 3,698 | DB/ファイル永続化、ランダム/ゲームロジック、大規模(3698行)、View多(26) |
| ✅ | general/exp | 1,783 | DB/ファイル永続化、画像描画(Pillow)、大規模(1783行) |
| ✅ | game/trpg | 1,420 | AIプロバイダ連携、DB/ファイル永続化、ランダム/ゲームロジック、外部API/フィード、View多(51) |
| ✅ | support/sns | 1,419 | AIプロバイダ連携、外部API/フィード、View多(47) |
| ✅ | general/weather | 1,335 | DB/ファイル永続化、画像描画(Pillow)、外部API/フィード、View多(25) |
| ✅ | game/zeta | 1,242 | AIプロバイダ連携、DB/ファイル永続化、View多(79) |
| ✅ | game/seizon | 1,209 | DB/ファイル永続化、画像描画(Pillow)、ランダム/ゲームロジック、外部API/フィード |
| ✅ | support/earthquake | 999 | DB/ファイル永続化、画像描画(Pillow)、外部API/フィード、View多(23) |
| ✅ | support/quest | 962 | AIプロバイダ連携、ランダム/ゲームロジック、外部API/フィード、View多(30) |
| ✅ | vc/hub | 591 | 外部API/フィード、外部プロセス起動、音声/Opus/FFmpeg連携、View多(23) |

## Tier C（62件）

| 状態 | 機能 | 行数 | 主な難所 |
|---|---|---:|---|
| ✅ | game/rta | 2,136 | 大規模(2136行) |
| ✅ | general/items | 1,495 | DB/ファイル永続化、ランダム/ゲームロジック、View多(22) |
| ✅ | general/workshop | 1,467 | DB/ファイル永続化、ランダム/ゲームロジック、View多(28) |
| ✅ | support/server_analytics | 1,346 | DB/ファイル永続化、画像描画(Pillow) |
| ✅ | game/uno | 1,339 | 画像描画(Pillow)、ランダム/ゲームロジック、View多(26) |
| ✅ | game/shogi | 1,301 | 画像描画(Pillow)、ランダム/ゲームロジック |
| ✅ | general/market | 1,277 | DB/ファイル永続化、画像描画(Pillow)、ランダム/ゲームロジック |
| ✅ | general/money_panel | 1,174 | DB/ファイル永続化、ランダム/ゲームロジック |
| ✅ | game/clan | 1,166 | DB/ファイル永続化、View多(28) |
| ✅ | general/garden | 1,130 | DB/ファイル永続化、画像描画(Pillow)、ランダム/ゲームロジック |
| ✅ | help/help | 1,116 | 、View多(37) |
| ✅ | support/person_analysis | 1,089 | DB/ファイル永続化、画像描画(Pillow) |
| ✅ | general/omikuji | 995 | DB/ファイル永続化、画像描画(Pillow)、ランダム/ゲームロジック |
| ✅ | support/ticket | 908 | 、View多(77) |
| ✅ | support/auth_panel | 895 | 、View多(49) |
| ✅ | game/poker | 892 | DB/ファイル永続化、ランダム/ゲームロジック |
| ✅ | general/role_shop | 868 | DB/ファイル永続化、View多(35) |
| ✅ | general/entry | 823 | ランダム/ゲームロジック、View多(24) |
| ✅ | support/roles | 823 | 、View多(44) |
| ✅ | general/news | 796 | 外部API/フィード |
| ✅ | game/koikoi | 765 | ランダム/ゲームロジック、View多(23) |
| ✅ | support/entry | 742 | 外部API/フィード |
| ✅ | game/chess | 732 | 画像描画(Pillow)、ランダム/ゲームロジック |
| ✅ | game/gacha | 718 | DB/ファイル永続化、ランダム/ゲームロジック |
| ✅ | game/sokunuke_rta | 627 | 音声/Opus/FFmpeg連携 |
| ✅ | support/server_setup | 606 | DB/ファイル永続化、View多(26) |
| ✅ | game/gomoku | 538 | 画像描画(Pillow)、ランダム/ゲームロジック |
| ✅ | game/wirecut | 529 | 画像描画(Pillow)、ランダム/ゲームロジック、View多(23) |
| ✅ | game/connect4 | 511 | 画像描画(Pillow)、ランダム/ゲームロジック |
| ✅ | general/shortcuts | 501 | 、View多(50) |
| ✅ | game/othello | 472 | 画像描画(Pillow)、ランダム/ゲームロジック |
| ✅ | game/hanabi | 444 | 画像描画(Pillow)、ランダム/ゲームロジック、View多(26) |
| ✅ | support/panel_v2 | 439 | 、View多(51) |
| ✅ | vc/saito | 426 | 音声/Opus/FFmpeg連携 |
| ✅ | general/gauge | 402 | 画像描画(Pillow)、ランダム/ゲームロジック |
| ✅ | game/sudoku | 376 | 画像描画(Pillow)、ランダム/ゲームロジック |
| ✅ | general/meme | 368 | 画像描画(Pillow)、外部API/フィード |
| ✅ | game/lottery | 364 | DB/ファイル永続化、ランダム/ゲームロジック、音声/Opus/FFmpeg連携 |
| ✅ | game/minesweeper | 363 | 画像描画(Pillow)、ランダム/ゲームロジック |
| ✅ | game/ruins | 355 | 画像描画(Pillow)、ランダム/ゲームロジック |
| ✅ | game/nonogram | 322 | 画像描画(Pillow)、ランダム/ゲームロジック |
| ✅ | game/bingo | 312 | 画像描画(Pillow)、ランダム/ゲームロジック |
| ✅ | support/bot_status | 298 | DB/ファイル永続化、画像描画(Pillow) |
| ✅ | vc/voice_media | 257 | 音声/Opus/FFmpeg連携 |
| ✅ | general/ai_ui | 241 | AIプロバイダ連携 |
| ✅ | general/web_search | 241 | スクレイピング/HTML解析、外部API/フィード |
| ✅ | support/allstats | 237 | 外部プロセス起動 |
| ✅ | game/game2048 | 234 | 画像描画(Pillow)、ランダム/ゲームロジック |
| ✅ | support/panel_recovery | 234 | AIプロバイダ連携、View多(25) |
| ✅ | support/api_client | 232 | DB/ファイル永続化、外部API/フィード |
| ✅ | general/common | 219 | AIプロバイダ連携、ランダム/ゲームロジック |
| ✅ | vc/common | 214 | 外部API/フィード、外部プロセス起動 |
| ✅ | support/terminal | 208 | 外部プロセス起動 |
| ✅ | general/story54 | 167 | 画像描画(Pillow) |
| ✅ | vc/match_image | 167 | 画像描画(Pillow)、外部API/フィード |
| ✅ | general/imakita | 151 | AIプロバイダ連携 |
| ✅ | general/shortcut_settings | 128 | AIプロバイダ連携 |
| ✅ | support/legacy | 127 | 音声/Opus/FFmpeg連携 |
| ✅ | game/dice | 86 | AIプロバイダ連携、ランダム/ゲームロジック |
| ✅ | general/d1_test | 69 | 外部API/フィード、外部プロセス起動 |
| ✅ | general/mood | 60 | AIプロバイダ連携 |
| ✅ | vc/voice_entry | 42 | 外部API/フィード、外部プロセス起動 |

## Tier D（96件）

| 状態 | 機能 | 行数 | 主な難所 |
|---|---|---:|---|
| ✅ | general/action_registry | 685 |  |
| ✅ | game/daifugo | 638 | ランダム/ゲームロジック |
| ✅ | game/nyokki | 638 | ランダム/ゲームロジック |
| ✅ | support/worldbox | 632 | DB/ファイル永続化 |
| ✅ | support/storage | 608 | DB/ファイル永続化 |
| ✅ | game/loveletter | 554 | ランダム/ゲームロジック |
| ✅ | support/bot_fixer | 540 | 、View多(38) |
| ✅ | support/common | 538 | ランダム/ゲームロジック、外部API/フィード |
| ✅ | support/globalchat | 528 | DB/ファイル永続化 |
| ✅ | support/logs | 522 |  |
| ✅ | support/public_ranking | 499 | DB/ファイル永続化 |
| ✅ | game/hoshi | 495 | ランダム/ゲームロジック、View多(21) |
| ✅ | game/nurupo_rta | 490 |  |
| ✅ | game/cipher | 489 | ランダム/ゲームロジック、View多(20) |
| ✅ | game/mendou | 482 | ランダム/ゲームロジック、View多(25) |
| ✅ | general/server_ranking | 472 |  |
| ✅ | game/babanuki | 471 | ランダム/ゲームロジック |
| ✅ | general/wallet | 468 |  |
| ✅ | game/doubt | 449 | ランダム/ゲームロジック、View多(21) |
| ✅ | game/janken | 448 | DB/ファイル永続化、ランダム/ゲームロジック |
| ✅ | game/shiritori | 447 | ランダム/ゲームロジック |
| ✅ | support/panel | 447 | 、View多(33) |
| ✅ | support/usage_stats | 445 | DB/ファイル永続化 |
| ✅ | game/shinkei | 444 | ランダム/ゲームロジック |
| ✅ | general/commentgacha | 431 | ランダム/ゲームロジック |
| ✅ | game/giveaway | 425 | DB/ファイル永続化、ランダム/ゲームロジック |
| ✅ | game/yotsuba | 417 | ランダム/ゲームロジック、View多(20) |
| ✅ | game/codenames | 412 | ランダム/ゲームロジック |
| ✅ | general/bg_cutout | 397 | DB/ファイル永続化 |
| ✅ | game/mining | 395 | DB/ファイル永続化、ランダム/ゲームロジック |
| ✅ | game/wordle | 390 | ランダム/ゲームロジック |
| ✅ | game/liardice | 385 | ランダム/ゲームロジック |
| ✅ | game/onenight | 382 | ランダム/ゲームロジック |
| ✅ | support/localization | 381 |  |
| ✅ | game/liequiz | 376 | ランダム/ゲームロジック |
| ✅ | game/quiz | 367 | ランダム/ゲームロジック |
| ✅ | game/justone | 353 | ランダム/ゲームロジック |
| ✅ | game/wordwolf | 352 | ランダム/ゲームロジック |
| ✅ | general/panel | 342 |  |
| ✅ | game/insider | 331 | ランダム/ゲームロジック |
| ✅ | support/muted | 322 | DB/ファイル永続化 |
| ✅ | support/daily_report | 307 | DB/ファイル永続化 |
| ✅ | vc/auto_start | 307 |  |
| ✅ | support/sticky | 304 |  |
| ✅ | game/highlow | 300 | ランダム/ゲームロジック |
| ✅ | support/guild_settings | 293 | DB/ファイル永続化 |
| ✅ | game/majority | 287 | ランダム/ゲームロジック |
| ✅ | general/fast_html | 283 | DB/ファイル永続化 |
| ✅ | game/ito | 277 | ランダム/ゲームロジック |
| ✅ | support/honeypot | 269 |  |
| ✅ | support/command_control | 266 |  |
| ✅ | general/quick | 259 |  |
| ✅ | support/levelup | 256 |  |
| ✅ | support/status_updater | 253 |  |
| ✅ | general/judgement | 249 | ランダム/ゲームロジック |
| ✅ | support/binjou | 244 | 、View多(20) |
| ✅ | support/errorhandler | 236 |  |
| ✅ | support/ngword | 229 | ランダム/ゲームロジック |
| ✅ | game/thirtyone | 225 |  |
| ✅ | support/auth | 223 |  |
| ✅ | support/guild_registry | 208 | DB/ファイル永続化 |
| ✅ | vc/voice_restore | 201 | DB/ファイル永続化 |
| ✅ | game/twochoice | 190 | ランダム/ゲームロジック |
| ✅ | game/guess | 189 | ランダム/ゲームロジック |
| ✅ | support/commentgacha | 187 |  |
| ✅ | general/translation | 181 |  |
| ✅ | support/bot_control | 173 |  |
| ✅ | support/messages | 173 |  |
| ✅ | vc/voice_recv_patch | 169 |  |
| ✅ | support/auto_defer | 168 |  |
| ✅ | general/action_usage | 165 |  |
| ✅ | support/log_viewer | 158 |  |
| ✅ | support/vc_auto_start | 157 |  |
| ✅ | vc/vc_feature_restore | 142 |  |
| ✅ | support/data_paths | 134 |  |
| ✅ | general/user_names | 131 |  |
| ✅ | general/judge_comment | 123 | 外部API/フィード |
| ✅ | game/flash | 114 | ランダム/ゲームロジック |
| ✅ | general/optout_ui | 111 |  |
| ✅ | support/voice_trigger | 105 |  |
| ✅ | support/autoreact | 103 |  |
| ✅ | general/whisper | 90 |  |
| ✅ | general/translation_settings | 86 |  |
| ✅ | general/optout | 83 |  |
| ✅ | support/emojis | 78 | ランダム/ゲームロジック |
| ✅ | general/attachment_wait | 73 |  |
| ✅ | support/clear | 62 |  |
| ✅ | general/libretranslate | 53 | 外部API/フィード |
| ✅ | general/economy_helpers | 52 |  |
| ✅ | support/public_share | 47 |  |
| ✅ | general/prompt_view | 44 |  |
| ✅ | support/stat | 38 |  |
| ✅ | vc/vosk_model | 38 |  |
| ✅ | support/api_retry | 28 |  |
| ✅ | general/ggrks | 27 |  |
| ✅ | support/embeds | 19 |  |

## 着手順
共通基盤 → D → C → B → A → S（音声は最後。Songbird 構造が別物のため）

## 既知の差分
- game/janken: 純粋判定のみ移植済み。賭け金預かり（escrow）・募集フロー・経済連携は未移植
- normalize（liequiz/justone/insider）: Python版は unicodedata の完全なNFKC。Rust版は全角英数→半角・半角カナ→全角カナ・濁点合成・空白除去・小文字化の範囲を自前実装で再現（互換文字の一部は未対応）
- game/loveletter: 原本ヘッダ説明は「王子×2」だが CARD_INFO 実体は1枚（計16枚）。実体を正とした
- game/sudoku: daily_seed の値はPython版と一致するが、乱数生成器の違いで生成盤面は一致しない（Rust版同士では決定的）
- game/wordle: デイリー答えは CPython互換MT19937を実装して Python版と一致をテストで固定済み。単語リスト（Assets）は未配置のため検証は引数渡し
- general/omikuji: 決定的抽選（ギルド×ユーザー×JST日付シード）は CPython互換MT19937＋SHA-512シード手順を自前実装し、Python版と同日の結果が一致することをオラクルで固定済み
- general/exp: Python の round() は banker's rounding（62.5→62）のため py_round で再現
- general/judgement: 配線済みだが分類エンジン(Needle)未移植のため利用不可メッセージを返す（Python版の NEEDLE_AVAILABLE=False と同挙動）
- general/mood: 配線済みだが Groq API 呼び出し（HTTPクライアント依存追加）が未実装でエラー文を返す
- 配線済みゲームの残高は当面 LocalWallet（data/wallet_local.json）で代替。実 wallet（Supabase users＋CAS）の配線時に差し替え
- game/jinrou: ローカル対局・AI 補完・代打ちに加え、バッチ BY でグローバル対局（合流・全チャンネル配信・Webhook 発言中継）、フェーズ境界スナップショットによる再起動復旧、役職確認の画像（Assets 28点を取り込み）を配線済み。残件は実機確認のみ: 実サーバー間の中継疎通と実機での再起動復旧は未実施（モック／単体テスト検証まで）。差分の詳細は DIFFERENCES.md の jinrou 行を参照
