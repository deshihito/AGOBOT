# DIFFERENCES.md — Python 原本との動作差分台帳（バッチ BL）

- 2026-12-06 の本番切り替え試行で判明した差分（修正済み）: グローバルコマンド
  登録の対象と定義が Python 本番と食い違っていた。Python 本番の公開スラッシュは
  ハブ6本（game/general/help/quick/support/vc）＋メッセージコンテキスト2本のみで、
  Rust 側は個別機能81本まで登録しようとしていた上、ハブの説明文が開発メモ文面に
  なっており、/general に余計な genre 引数が付いていた。登録対象を8本に絞り、
  説明文・引数を本番登録内容（実物取得して照合）と一致させ、回帰テスト
  （main.rs の global_registration_matches_python_production）で固定した。
  あわせて Entry Point コマンド（type=4、launch）を保持しない一括更新が
  Discord 50240 で全体拒否される問題へ、Python 版 sync_application_commands と
  同じ保持方式で対応。登録は起動を止めないバックグラウンド実行にし、
  手動の !sync（管理者のみ）も移植した。

AGOBOT（Rust 移植版）と Python 原本（BOT main `0b5528a`）の間で、ユーザーに見える
動作差分を一覧化したもの。`src/` 配下の TODO・差分・代替・未配線コメント
（467 行 / 219 ファイル）とファイル冒頭コメントを全件抽出し、原本と照合した。

- 分類: **修正可能**（コードだけで直せる）/ **要素材**（フォント・画像・データ等の
  素材が要る）/ **要実機**（Discord 実機・実 DB・外部サービスでの確認が要る）/
  **方式限界**（Discord API やライブラリ方式の制約で同一にはできない）
- 内部実装だけの差分（ユーザーに見える挙動が変わらないもの）は対象外とした
  （対象外の内訳: general 領域46件、support 領域79件、vc＋logic/game 領域16件）。
- 「本バッチで修正済み」とある項目はバッチ BL（port/compat-games）で原本挙動に
  合わせたもの。「バッチ BS で修正済み」は port/compat-games2 での追加修正。
- バッチ BS の CV2 変換（台帳に個別行が無いもの）: /general の dispatch 先
  サブパネル（items / workshop / 加工機購入 / craft / mining / lottery＋購入 /
  steal / market / gacha / clan）の送信・編集・タイムアウト無効化、
  exp_status / exp_ranking の dispatch（defer → CV2 followup＋カード/ボード
  画像＋操作ループ）、weather パネルと定時投稿設定、shortcuts 管理パネル、
  support の panels2 画面群（sticky / honeypot / vc_auto_start / role_panel /
  auth / ticket 設定 / globalchat 等の共通描画経路）。原本が素の Embed 応答の
  もの（steal のルール表示、チケット担当ピッカー、公開チケットパネル等）は
  原本どおり V1 のまま。
  合わせたもの。
- 2026-12-05 のバッチ BQ（port/compat-general）で general / support 領域の
  「修正可能」項目を消化し、BM / BN / BO で解消済みだった項目も現状欄を
  更新した。「解消済み」とある行が対象。残る主な項目は quick / shortcuts の
  実行委譲（ShortcutMessageInteraction 相当の抽象待ち）、
  server_setup のパネルボタン、public_ranking の DB 由来行。
- 2026-12-05 のバッチ BU（port/compat-support2）で luna_ai のストリーミング
  等5件、ops の PTY・all_stats、panels2 の分析画像、earthquake の投稿形式、
  pay の COIN 素材、exp のレベルアップカードのテーマ配線を解消した。
- 2026-12-05 のバッチ BT（port/compat-delegation）で実行委譲の抽象
  （ActionSource: Component / Command / Modal / Message の4起点）と
  パネル再表示の共通入口（panel_open）を新設し、quick / shortcuts の
  実行委譲、support パネルのジャンルワープとショートカット登録、
  server_setup の welcome ボタン、panel_recovery の残りを解消した。
  残るのは shortcuts の vc / game メッセージ実行のみ（開始系が
  poise Context 本体のため、メッセージ起点では案内文を送る）。
- 2026-12-05 のバッチ BY（port/jinrou-global）で jinrou のグローバル対局
  （合流・配信・Webhook 発言中継）、スナップショット復旧、役職確認の画像を
  配線した。各行の現状欄に詳細と残件（実機確認）を記載。
- 2026-12-05 のバッチ BV（port/compat-ranking）で public_ranking の DB 由来行
  （コイン／RTA／サーバーボード＋名前解決＋updated_at の UTC 化）、auto_start の
  music_panel 本体、music 復旧時のパネル再装着、saito の参加者ボードを解消した。
  各行の現状欄に詳細を記載。
- 2026-12-05 のバッチ BW（port/compat-final）で残項目を最終掃討した:
  doubt のメイン画面 CV2 化＋共通トランプ描画基盤の新設、shogi の座標
  モーダル配線、sudoku のデイリー問題の Python 完全一致、ai_ui / optout /
  translation / quest・sns 通知 / radio パネルの CV2 化、フォント素材
  一式の取り込み（welcome / meme を解消）。miq のカラー絵文字と
  shortcuts の vc/game メッセージ実行は方式限界へ再分類した。
  hoshi の詰み挙動は再現是非の判断待ちとして残置（判断材料を同行に追記）。

## ゲーム系

| 機能 | 原本の挙動 | Rust版の現状 | 分類 |
|---|---|---|---|
| doubt（ダウト） | ロビー最大99人。手番タイマー無し（本人が出すまで待つ）。手札セレクトは25枚×最大5行に分割し待ち時間180秒。勝者は party_ranking に記録 | 本バッチで修正済み（99人・タイマー撤去・分割セレクト180秒・記録追加）。バッチ BW で残りも修正済み（メイン画面を GameControlView 形の CV2 にし、ボタン4つ常時表示・本文を原本形式に統一。場の山は doubt_field.png、手札確認は doubt_hand.png、審議結果は doubt_reveal.png の画像付き。共通トランプ描画基盤 card_image を新設） | 解消済み |
| uno | ロビー最大99人 | 本バッチで修正済み（99人） | 修正可能 |
| liardice（ライアーダイス） | 宣言 View の60秒のみ。時間切れの自動チャレンジは無い | 本バッチで修正済み（180秒自動チャレンジを撤去、宣言モーダル60秒） | 修正可能 |
| mendou | 無操作で終了しない。PassView 60秒 | 本バッチで修正済み（300秒無操作終了を撤去、60秒） | 修正可能 |
| koikoi（こいこい） | 手番120秒、時間切れは CPU ロジックが代行する。手札 View 55秒、盤面パネル150秒 | 本バッチで修正済み（120秒・55秒・150秒）。バッチ BS で追加修正（時間切れ通知を原本形式の別メッセージに分離、ハブのモード反映は hub 行を参照） | 修正可能 |
| codenames | 盤面パネルは無期限。無操作終了なし | 本バッチで修正済み（900秒の無操作終了を撤去） | 修正可能 |
| babanuki（ババ抜き） | 手番30秒、時間切れは d1 代打ち（失敗時ランダム引き）。引く位置は位置ごとのボタン。終了時に勝者を記録（人間2人以上・勝者≠Bot） | 本バッチで修正済み（30秒・ランダム引きフォールバック・記録追加）。引く位置はセレクト＋ページング（25件制限のため）。バッチ BS で d1 代打ち本体も配線済み（接続コードまで実装、実疎通は未実施） | 修正可能（d1 は要実機） |
| daifugo（大富豪） | 終了文面は結果行の列挙＋自動終了時の前置文＋人間2人未満の注記。条件を満たせば勝者を記録 | 本バッチで修正済み（文面と記録を原本形式に統一） | 修正可能 |
| 復旧セッション（shinkei/gomoku/connect4/othello） | 再起動で復旧した対局も通常対局と同じ手番タイマーで進む | 本バッチで修正済み（復旧セッションにも手番タイマーを実装。shinkei 30秒で手番スキップ・連続時間切れで終了、gomoku/connect4 60秒でランダム着手、othello 60秒でパス扱い） | 修正可能 |
| shinkei（神経衰弱） | 時間切れは d1 代打ち（core/autoplay、失敗時はフォールバック） | バッチ BS で修正済み（通常対局・復旧セッションとも d1 代打ちを配線。オフ・不発時は原本どおり手番スキップ。接続コードまで実装、実疎通は未実施） | 修正可能（d1 は要実機） |
| hoshi（星取り） | フェーズパネルの期限が切れるとボタンが押せなくなり進行不能になる | 期限切れでも新しいパネルを出し直して継続できる（原本の詰み挙動は再現していない）。判断材料（バッチ BW 追記）: 再現すると期限切れのたびに対局参加者全員が進行不能になり、得られるのは「原本どおり」という一点のみで利用者側の利益は無い。再現自体は容易（期限切れで新パネルを出さずボタンを無効化するだけ）。再現するかはユーザー判断待ちとし、本バッチでは実装していない | 修正可能（再現の是非は要判断） |
| shogi（将棋） | 打ち筋は番号セレクト（ShogiMoveSelect）が主入力で、座標入力モーダル（ShogiCoordinateModal）が補助導線。パネルは GamePanelView（V2） | バッチ BW で修正済み（台帳の従来記述が実態と逆だったため訂正: 主入力の番号セレクトは実装済みで、未配線だった座標モーダル導線を配線し、初期パネルも GamePanelView 形の CV2 に統一） | 解消済み |
| wordwolf（ワードウルフ） | チャレンジはメンションで指名する。60秒ごとに経過報告（残り時間・チャレンジ残り・生存者）を告知する | バッチ BS で修正済み（チャットメンション方式に書き換え、notice 方式の告知・60秒ごとの経過報告・ワード確認パネル（CV2）・判定/結果の文面を原本どおりに。ロビーは最大99人） | 修正可能 |
| hub（ゲームハブのオプション） | daifugo のルール選択・koikoi のモード・wordwolf のお題リストがロビー設定に反映される | バッチ BS で修正済み（daifugo の 8切り/スペ3返し（ロビー備考にも表示）、koikoi の CPU モード即時開始（難易度は原本でも未使用のため受け取るだけ）、wordwolf のワードリストを反映） | 修正可能 |
| jinrou（人狼） | 強制終了ボタンは即時終了する。実況ログは時系列順 | バッチ BS で修正済み（force_end で即時に終了状態へ倒し、各フェーズの待ちスライスを最大2秒に短縮。夜の実況ログは night_actions の挿入順（IndexMap 化）で出力。終了メッセージも原本文面に統一） | 修正可能 |
| jinrou（グローバル対局） | 単一の共有ゲームに他サーバーが合流し、送信は全参加チャンネルへ配信（GlobalChannelProxy）。議論中の発言は Webhook「Jinrou-Global」で他チャンネルへ中継（1秒間隔制限・メンション無効化） | バッチ BY で配線済み（Data.jinrou_global に共有セッションを保持し、送信・パネルは全チャンネルへ配信、パネル操作は全コピーから収集。合流ボタンと発言中継も原本どおり）。差分: 再戦ボタンは発信チャンネルのコピーでのみ待つ（原本は全コピーの View が同じコールバックを受ける）。実サーバー間の疎通はモック検証までで、実機確認は未実施 | 要実機 |
| jinrou（スナップショット復旧） | フェーズ境界（役職配布直後／夜の開始／昼の開始／投票確定直後）で game_restore に保存し、再起動後に境界から再開する。グローバル対局は対象外 | バッチ BY で配線済み（snapshot.rs が同形式で保存、起動時に再開パネル＋対局タスクを起動）。実 DB 相当（data/game_restore.json）での往復は単体テストで検証済み、実機での再起動復旧は未実施 | 要実機 |
| jinrou（役職確認の画像） | 役職ごとに Assets の PNG を MediaGallery で表示する | バッチ BY で素材28点を原本から取り込み配線済み。表示は Embed の画像で近似（MediaGallery ではない） | 方式限界 |
| gambling（ギャンブル） | 所持アイテムの効果が賭けに反映される | バッチ BS で修正済み（スロットのお祓い棒（6の重み抑制）・没収ガード（消費してペナルティ変換）・悪魔的な報酬（25%で没収額の2倍をバンクロールから支払い）を items ストアへ配線） | 修正可能 |
| bingo | カード・全体盤は画像で表示する | バッチ BM で修正済み（カード・全体盤とも PNG 画像で表示） | 修正可能 |
| sudoku | デイリー問題は日付シード（SHA-256 ベース）から `random.Random` で決定的に生成され、その日の問題は固定 | バッチ BW で修正済み（CPython 互換の乱数列＝init_by_array によるシード展開＋`_randbelow` 方式の shuffle を実装し、デイリー問題が Python 版と完全一致。原本を実実行したオラクル照合テスト付き） | 解消済み |
| insider | お題当て判定の正規化は unicodedata の NFKC で、互換文字や一部の分解も変換される | バッチ BS で修正済み（unicode-normalization クレートの本物 NFKC に置換） | 修正可能 |
| justone | ヒントの重複判定と回答判定の正規化は unicodedata の NFKC | バッチ BS で修正済み（unicode-normalization クレートの本物 NFKC に置換） | 修正可能 |
| liequiz | 嘘の答えと本物の一致判定の正規化は unicodedata の NFKC | バッチ BS で修正済み（unicode-normalization クレートの本物 NFKC に置換） | 修正可能 |

## VC 系

| 機能 | 原本の挙動 | Rust版の現状 | 分類 |
|---|---|---|---|
| vc/music | `/music` の speed（再生速度）・eq・spatial（立体音響）・files（音声ファイルID一覧）が ffmpeg フィルタ／HRTF／DB 連携で動作する | 解消済み（speed／eq／files はバッチ BN で実装済み。spatial の DSP 本体はバッチ BX で logic/vc/spatial.rs へ移植し、再生経路にも接続した: 実測 KEMAR HRTF・実測スピーカー FIR/指向性・空気吸収（ISO 9613-1）・5帯域 Butterworth 分割・帯域別回転＋WFS タップ・FDN リバーブ（初期反射＋フィードバック遅延網）を Python 原本の実測オラクル（フレーム RMS/ピーク統計・帯域応答・FDN インパルス応答）で検証済み。eq='spatial' の曲は ffmpeg の s16le 出力を SpatialPipeSource でフレーム変換して流し、パラメータはフレームごとにギルド状態から読み直す） | 解消済み |
| vc/music | Spotify プレイリストの URL を渡すと展開して全曲をキューへ投入する | バッチ BR で修正済み（認証不要の embed スクレイピングで曲目を取得し、原本どおり ytsearch1 変換・上限50件・ステータス文言でキューへ投入） | 修正可能 |
| vc/music | 再生履歴は `data/music_history.json` に永続化され、Bot 再起動後も残る | バッチ BR で修正済み（原本形式で永続化し、5件／10秒のフラッシュ判定で書き出す） | 修正可能 |
| vc/music | Bot 再起動時、スナップショットから再生状態（キュー等）を、人が残っている VC へ通知なしで自動復旧する | バッチ BR で修正済み（節目保存＋30秒定期保存、起動時に復旧）。保存済みパネルへの再装着もバッチ BV で修正済み（保存済みメッセージを取り直して駆動ループを付け直す。取れない場合は参照を落とし、新規投稿はしない＝原本 restore.py の作法どおり） | 修正可能 |
| vc/voice（/vc パネル） | パネルは timeout=None の永続 View で、時間が経っても操作できる | バッチ BR で修正済み（コレクタの制限時間を撤去し無期限化） | 修正可能 |
| vc/voice（/vc パネル） | パネルから music_search（楽曲検索・追加）／tts_say／tts_config を実行できる | バッチ BR で修正済み（music_search を配線し、再生開始まで music 側へ委ねる。tts_say／tts_config は配線済みだったことを確認） | 修正可能 |
| vc/tts | say／settings はモーダルで入力する | バッチ BN で修正済み（モーダル方式） | 修正可能 |
| vc/tts | tts.quest の API キーが Python 版に内蔵され、常にキー付きで合成 API を呼ぶ | 環境変数 `TTS_QUEST_API_KEY` の読み取りは配線済み（バッチ BW で確認）。キーが無ければキー無しで呼ぶため、キー無し時の制限・可否の範囲で挙動が変わりうる。残るのは実キーでの疎通確認のみ | 要実機 |
| vc/auto_start | 新規セッション時に各機能の `_xxx_impl` を実行し、開始メッセージをまとめて中継投稿する | バッチ BR でまとめ中継の形式（成功行・失敗行の Embed 中継、失敗理由の整形、排他／無人ガード）は原本に合わせた。各機能の開始は poise Context の構造上 `_xxx_impl` 直呼びができず、serenity レベルの等価な開始処理を実行する | 方式限界（開始呼び出しの形のみ） |
| vc/auto_start | music_panel の自動開始ではミュージックパネル本体を出す | バッチ BV で修正済み（パネル駆動の impl 群を応答口の抽象で poise／serenity 両対応にし、serenity レベルの投稿関数 post_panel_serenity＋駆動ループで本体をそのまま出す。成否は原本どおりパネル参照が立ったかで検証。同一チャンネル確認はパネルを開いた人でなくボタンを押した人に対して行う形に是正し、_panel_impl の note_self_started とスナップショット保存も追加） | 修正可能 |
| vc/globalvc | テキスト中継は Webhook で投稿者名・アバターを再現して投稿する | バッチ BN で修正済み（Webhook 中継） | 修正可能 |
| vc/globalvc | Bot 再起動後は restore.py が保存済みの参加状態からルーム接続を自動復旧する | バッチ BR で修正済み（参加詳細を保存し、起動時にルーム接続を自動復旧。通知は送らない） | 修正可能 |
| vc/karaoke | ASR はローカル Vosk モデルで、API キー不要（モデルがあれば開始できる）。認識結果で歌詞一致率を採点する | Sarashina ASR を使うためキー未設定時は開始自体できず、認識・採点結果も ASR エンジン差で変わりうる。Vosk はネイティブ libvosk とモデル素材が前提で、現行の Rust スタックには無いため再現不可 | 方式限界 |
| vc/karaoke | 字幕・結果は Webhook「Karaoke-Lyrics」から字幕風に投稿する | バッチ BR で修正済み（Webhook「Karaoke-Lyrics」を find-or-create し、原本形式で字幕投稿する） | 修正可能 |
| vc/karaoke・vc/rec・vc/transcription・vc/voicechanger・vc/echo（vc_feature_restore） | Bot 再起動後、人が VC に残っていれば、保存した設定で各機能のセッションを新規に再開する | バッチ BR で修正済み（5機能ともスナップショット保存＋起動時再開を配線し、接続の全解放時にもクリアする）。なお echo は Python 原本に restore.py が無く、共通形式で新規実装した（原本に無い挙動の追加） | 修正可能 |
| vc/saito | マッチ開始時に参加メンバー一覧の画像カードを送る | バッチ BR で修正済み（match_image 準拠のカード画像を両サーバーへ送信）。「参加メンバーを表示」ボタンと参加者ボードもバッチ BV で実装済み（開始カード画像にのみボタンを両サーバーへ付け、押した人だけに見える leaderboard 形式ボードを ephemeral で返す。両セクション合計60件上限・accent (37, 99, 235)。並び順は原本の VC 参加順をキャッシュから復元できないためユーザー ID 順で安定化） | 修正可能 |
| vc/saito | 音声は Opus パケットをそのまま相手サーバーへ転送する | Songbird の復号済み PCM をミックスして転送するため、音質・遅延が変わりうる | 方式限界 |
| vc/radio | ストリーム切断時は FFmpeg の `-reconnect 1 -reconnect_streamed 1 -reconnect_delay_max 5` が一次復旧する | バッチ BR で修正済み（FFmpeg 子プロセス入力に原本の再接続オプションを付けて一次復旧させ、プロセス終了時はスーパーバイザーが引き継ぐ。ffmpeg が無い環境では HttpRequest にフォールバック） | 修正可能 |
| vc/radio | スーパーバイザーが全ギルドの設定を走査するため、Bot 再起動直後から 24/7 ラジオの復帰が始まる | バッチ BR で修正済み（監視対象を実行状態のあるギルド ∪ radio 設定を持つ全ギルドにし、起動直後から復帰が始まる） | 修正可能 |
| vc/radio（パネル） | RadioPanelView: Embed は build_panel_embed（タイトル「📻 ラジオ」、色は常時 0x35B6F2、「状態」フィールドに再生中/局/チャンネル/24/7 を集約、「使い方」フィールド、フッター）で ephemeral 送信。局セレクトは placeholder「流すラジオ局を選ぶ」、選択肢ラベルは「局名 — 説明」、現在の局が既定選択で、選択だけでは再生を開始しない。ボタンは「▶ 再生開始」(radio:start / success)「⏹ 停止」(radio:stop / danger)「🔁 24/7 切替」(radio:toggle247 / primary) の3つ。各ボタンの結果は ephemeral の followup で原本文面を返し、停止は 24/7 も OFF にして保存する。View の timeout は 300 秒 | バッチ CB で修正済み（Embed を build_panel_embed どおりに再構成し色も常時 0x35B6F2 へ。パネルは ephemeral 送信・timeout 300 秒へ。セレクトは placeholder・ラベル「局名 — 説明」・現在の局の既定選択を実装し、選択は保持のみで再生しない形へ。ボタンを原本の3つ・custom_id・ラベル・スタイルへ差し替え、開始/停止/24/7 切替の各ハンドラを RadioPanelView のコールバックどおりに書き直した: 結果は全て ephemeral followup で原本文面、停止は playing/always_on 両方を保存して落とす、24/7 ON 時はセッション→自分の VC→保存済みの順でチャンネルを決めて保存・開始まで行う。開始の失敗は VoiceBusy 相当（使用中文）とその他で文面を分岐） | 解消済み |
| vc/rec | 録音開始時に、開始者のメンションと「ボイスチャンネル **○○** の音声が録音されます（最長N分）。録音されたくない人は退出してください。」を含む告知を全員に見えるメッセージで投稿する | バッチ BR で修正済み（開始者メンション＋原本文面の告知を全員可視で投稿。原本に追加の告知挙動は無かった） | 修正可能 |
| vc/transcription | Sarashina のキーは複数キー規約で集められ、HTTP 429 のときは予備キーへ切り替えて同じリクエストを再試行する | バッチ BR で修正済み（429 のときだけ予備キーへ切り替え、Retry-After を尊重してクールダウン。karaoke の ASR も同じ経路で対応） | 修正可能 |
| vc/transcription | 発話中判定は discord.py の speaking 状態を使う | Songbird の VoiceTick に現れた話者を「発話中」として渡すため、発話の区切り方・投稿単位が変わりうる。受信基盤が VoiceTick ベースの復号済み音声で組み立てられており、speaking イベント駆動への置き換えは基盤の作り替えになる | 方式限界 |
| vc/transcription（logic） | scipy がある環境では resample_poly で 48kHz→16kHz 変換して ASR へ送る | バッチ BR で修正済み（scipy resample_poly のフィルタ設計を実装し、Python オラクルと照合）。f32／f64 の積算順差により int16 化後に最大1 LSB のずれが少数サンプル（実測最大4/1600）に出うる | 修正可能 |
| vc/karaoke（logic） | 歌詞整形 clean_text は Python の `\w`（Unicode 単語文字）で判定する | バッチ BR で修正済み（Python `\w` の Unicode 15.0 セマンティクスに完全一致する範囲表を実装し、全コードポイント照合で不一致0件。あわせて原本に無い小文字化を撤去）。本番 Python の Unicode が 15.1 以降だと新規割当文字で差が出うる | 修正可能 |
| vc/trigger | 登録音声は EnCodec（6kbps）で圧縮保存され、登録済みの `.ecdc` ファイルがそのまま再生される | WAV のまま保存する形式に変わり、Python 版で登録した既存の `.ecdc` ファイルは Rust 版では再生できない。復号には EnCodec のニューラルモデルと推論ランタイムが要り、現行スタックには無いため再現不可 | 方式限界 |
| vc/trigger | トリガー音声は共有ミキサーへ "trigger" ソースとして重ねて再生され、音楽再生中でも同時に鳴る | Songbird の通常トラックとして再生するため、音楽再生中はキューの都合で重ならない場合がある。Songbird は通話ごとに1トラック再生が前提で、音楽トラックと独立した重ね再生の口が無い | 方式限界 |
| vc（パネル全般） | パネルは Components V2 で表示する | 主要パネルはバッチ BO で、/vc パネルはバッチ BR で Components V2 化済み。radio パネルもバッチ BW で PanelLayoutView 形に CV2 化済み | 解消済み |

## general 系

| 機能 | 原本の挙動 | Rust版の現状 | 分類 |
|---|---|---|---|
| general/ai | 数式を含む回答は matplotlib の PNG 画像を添付して表示する | 解消済み（BN の ai_math で PNG 画像化）。自前 mathtext サブセットのため matplotlib とピクセル単位では一致しない | 方式限界（残差分） |
| general/ai | PDF / DOCX 添付は pypdf / python-docx でテキスト抽出して AI に渡す | 解消済み（BN で抽出を実装）。改行位置等が完全一致しない場合がある | 解消済み |
| general/ai | リンク本文は charset 推定を行って読み取る | 解消済み（BQ: encoding_rs で候補順に厳密デコード） | 解消済み |
| general/bg_cutout | 結果レコードは bot_kv（遠隔バックエンド含む）経由で Web から Bot へ渡り、30秒ポーリングで発行元チャンネルへ投稿される | バッチ BW で実態に合わせて更新: KvStore は env BOT_API_BASE_URL / BOT_API_KEY 設定時に既定で遠隔バックエンドへ接続し、ポーリングの load_all も遠隔 fetch_all を読む（コード側の接続は完了済みだった）。残るのは Web が書いた結果を Bot が実際に拾えるかの実機疎通確認のみ | 要実機（コード側は解消済み） |
| general/commentgacha | 抽選窓はピボットの直後50件（古い側から） | 解消済み（BQ: discord.py の after 意味論を実物確認し、単発取得＋ID昇順整列で同じ窓集合に） | 解消済み |
| general/commentgacha | BOT fixer のコマンド制限（モード判定＋レート制限＋管理者バイパス）が効く | 解消済み（BQ: 共通 guard_message へ委譲） | 解消済み |
| general/commentgacha | 再投稿時のアバターは投稿者の表示アバター（ギルドアバター優先） | 解消済み（BQ: ギルドメンバーの face() 優先） | 解消済み |
| general/commentgacha | チャンネル指定は #名前 でも解決できる | 解消済み（BQ: キャッシュが無い場合は API でチャンネル表・スレッドを引く） | 解消済み |
| general/exp | レベルアップ通知はレベルアップカード画像付き | 解消済み（BM でカード画像化。バッチ BU で KV levelup_card_prefs からユーザー別テーマを読む配線も追加し、テーマ切替の循環・ラベルも原本どおり実装） | 解消済み |
| general/exp | ステータス確認はステータスカード画像で表示する | 解消済み（BM でカード画像化） | 解消済み |
| general/exp | EXP ランキングはランキングボード画像（白基調リーダーボード）で表示する | 解消済み（BM でボード画像化） | 解消済み |
| general/exp | サーバー活動ボード（activity_board）が /general パネルから開ける | 解消済み（BQ: activity_board_embed を実装し dispatch 接続） | 解消済み |
| general/fast_html | 結果 View は TTL 3600秒で自動無効化され、リンクが失効する | 解消済み（BQ: 発行時刻＋3600秒を保持し、操作時に期限切れを purge） | 解消済み |
| general/garden | 庭は render_garden_png の画像で表示する | 解消済み（BM で PNG 化） | 解消済み |
| general/gauge | ゲージ盤面は PNG 画像（render_gauge）で表示する | 解消済み（BQ: render_gauge を移植し全経路に添付） | 解消済み |
| general/gauge | 勝者は party_ranking に記録される | 解消済み（BQ: 終了時に勝者全員を record_wins で記録） | 解消済み |
| general/imakita | BOT fixer のコマンド制限（モード判定＋レート制限＋管理者バイパス）が効く | 解消済み（BQ: 共通 guard_message へ委譲） | 解消済み |
| general/items | パネルは items_panel_png の画像付きで表示する | 解消済み（BQ: economy_image のパネル PNG 化） | 解消済み |
| general/lottery | パネルは PNG 画像で表示し、前回結果の当選者はユーザー名テキストで表示する | 解消済み（BM で PNG 化、BQ で当選者名を表示名に） | 解消済み |
| general/market | パネルには matplotlib のチャート画像（market_chart.png）が付く | 解消済み（BM でチャート画像化） | 解消済み |
| general/meme | テキスト折り返しは _miq_wrap の行頭禁則・英単語優先で行う | 解消済み（BQ: _miq_wrap を移植） | 解消済み |
| general/meme | ベース画像は PIL の convert("RGB") で RGB 化してから描く | 解消済み（BQ: 全ピクセルのアルファを 255 に落としてから描画） | 解消済み |
| general/meme | フォントが見つからない場合は PIL の load_default フォールバックで生成を続ける | バッチ BW でフォント素材一式（assets/fonts 18書体＋ルート font.ttf）を原本リポから取り込み済みのため、配布状態では同梱フォントが常に見つかり、生成エラー経路には到達しない。PIL load_default 相当のフォントレス描画フォールバック自体は未実装（素材が皆無の環境では生成エラーになる） | 解消済み（素材取り込み） |
| general/miq | カラー絵文字は Noto Color Emoji のビットマップフォントで描画される | NotoColorEmoji.ttf は原本リポに実在するが、ab_glyph は CBDT ビットマップフォントを描画できないため、素材を取り込んでも描画できない（バッチ BW で確認し方式限界へ再分類）。描けない単位は落とす（カラー絵文字が画像から消える） | 方式限界 |
| general/miq | 引用文中のロール/チャンネルメンションは実名に置換される（clean_content） | 解消済み（BQ: ロール一覧・チャンネルを API でも引く） | 解消済み |
| general/miq | レアリティ・配色・散布系（星空/ハート等）の抽選は Python random の列で決まる | 乱数列が Python と一致しない（重み・分布・範囲は同一、MD5 由来の決定的値は一致） | 方式限界 |
| general/miq | note フォーマットの写真は expand 付きで傾けて配置される | 解消済み（BQ: expand 拡張＋回転方向を PIL に一致）。補間が Bilinear で PIL の Bicubic とは厳密には一致しない | 解消済み（残差分あり） |
| general/miq | 設定パネルは Components V2 で表示する | 解消済み（BO で miq 設定/拒否パネルを CV2 化。生成物ビューは原本自体が V1） | 解消済み |
| general/money_panel | ステータスはステータスカード画像（status_panel_png）付きで表示する | 解消済み（BM でカード画像化） | 解消済み |
| general/money_panel | ロールショップ／プレイヤー状況／ギャンブル系（スロット・ダブルアップ・ブラックジャック・BJ対決・ダイス）のボタンが各機能を開く | 解消済み（BQ: dispatch 委譲と gambling の open_from_panel を接続） | 解消済み |
| general/panel | /general パネルからギャンブル系アクションも起動できる | 解消済み（BQ: dispatch にギャンブル分岐を追加） | 解消済み |
| general/panel | パネルは Components V2 で表示する | 解消済み（BO で CV2 化） | 解消済み |
| general/omikuji | 結果は札画像（PNG、ゲーミングフォーマットはアニメーション GIF）で表示する | 解消済み（BQ: render.py を移植、テーマ4種＋GIF） | 解消済み |
| general/omikuji | メッセージ発動は日本語設定（guild_locale = ja）のサーバーでのみ起こる | 解消済み（BQ: guild_settings の localization を読んで判定） | 解消済み |
| general/omikuji | BOT fixer のコマンド制限（command_control.guard_message）が効く | 解消済み（main.rs のメッセージフックで guard_message 経由。BQ で実物確認） | 解消済み |
| general/pay | 送金完了通知は coin_embed の画像付きで表示する | 解消済み（BQ: coin_embed を実装。バッチ BU で原本リポの Assets/COIN.png 実物を取り込み済み） | 解消済み |
| general/quick | 選んだアクションは root ごとの既存 dispatch へ委譲されてそのまま実行される | 解消済み（BT: ActionSource 抽象を新設し全 root を実行委譲。general / support / help は ActionSource 経由、vc は dispatch_panel_action、game は hub::dispatch_start へ poise Context で委譲） | 解消済み |
| general/quick | レジストリには general / vc / game / support / help の全 root のアクションが含まれ、候補に出る | 解消済み（BQ: game / support の供給元を接続） | 解消済み |
| general/role_shop | カタログは role_shop_panel_png の画像で表示する | 解消済み（BM で PNG 化） | 解消済み |
| general/role_shop | 10分ごとの定期スイープ（sweep_loop）で期限切れロールが自動で外れる | 解消済み（BQ: 起動時スイープ＋600秒間隔ループを登録） | 解消済み |
| general/seizon | ランキング盤面・時間帯分析グラフは PNG で表示する | 解消済み（BQ: 高度ランキング盤面と時間帯グラフを PNG 化） | 解消済み |
| general/seizon | on_presence_update でオンライン状態の変化も活動として記録し、高度・分析に反映する | 解消済み（BQ: PresenceUpdate フックから記録）。Discord 開発者ポータルで Presence Intent の有効化が必要 | 解消済み（要ポータル設定） |
| general/server_ranking | 盤面は PNG（board.py）で、サーバーアイコン付きで表示する | 解消済み（盤面 PNG は実装済みだった。BQ で実物確認） | 解消済み |
| general/server_ranking | サーバー分析の収集（メッセージ/VC の記録）が常時走り、ランキングにデータが貯まる | 解消済み（support runtime が同じ server_analytics.json へ記録。BQ で実物確認） | 解消済み |
| general/shortcuts | 登録したトリガーメッセージを送るとショートカットが実行される | 一部解消（BT: general / support / help は ActionSource::Message で Python 版 ShortcutMessageInteraction 相当に実行。vc / game は開始系が poise Context 本体のためメッセージ起点では実行できず、案内文「このショートカットはメッセージからは実行できません。/quick かパネルから実行してください。」を送る）。残る vc / game は、開始系が poise Context 本体（コマンド実行文脈）を要求し、メッセージ起点ではそれを捏造できないため方式限界（バッチ BW で再分類） | 方式限界（vc/game のメッセージ実行のみ） |
| general/story54 | 54字ぴったりなら原稿用紙風 PNG を公開投稿する | 解消済み（BQ: 原稿用紙風 PNG を移植） | 解消済み |
| general/translation | 再投稿時のアバターは display_avatar（ギルドアバター優先） | 解消済み（BQ: メンバー取得で face() を優先） | 解消済み |
| general/translation | 設定パネルは /general 本体の V2 パネルで表示する | バッチ BW で修正済み（Components V2（PanelLayoutView 形）の ephemeral パネルで表示・再描画。タイムアウト時は原本 PanelLayoutView の既定動作どおりメッセージを削除） | 解消済み |
| general/weather | 予報はカード PNG 画像（render_forecast_png、定時投稿の全国天気は render_national_png）で出す | 解消済み（BM でカード画像化） | 解消済み |
| general/workshop | パネルは workshop_panel_png / craft_panel_png の画像付きで表示する | 解消済み（BQ: 両パネルを PNG 化） | 解消済み |
| general/workshop | 合成するとクランへ貢献ポイント（clan.award_points）が入る | 解消済み（BQ: 合成成功時に award_points を接続） | 解消済み |
| general/judgement | 分類はローカルライブラリ Needle（重み needle3.cact をローカル実行）で行う | Needle を Rust から呼べないため、HTTP 経由の LLM 分類に置換済み（スキーマは原本どおりプロンプト化）。分類結果が原本と一致する保証はない | 方式限界 |
| general/ai_ui | AI 既定モデル／思考強度のパネルは Components V2 で表示する | バッチ BW で修正済み（Components V2（PanelLayoutView 形）で表示し、ページ切替も CV2 の更新応答で再描画） | 解消済み |
| general/optout | オプトアウト設定パネルは Components V2 で表示する | バッチ BW で修正済み（Components V2（PanelLayoutView 形）で表示し、切替のたびに CV2 の更新応答で再描画） | 解消済み |
| help | パネルは Components V2 で表示する | 解消済み（BO で CV2 化） | 解消済み |
| help | View はタイムアウト（600秒）でメッセージが削除される | 解消済み（BQ: 600秒無操作でメッセージ削除＋状態破棄） | 解消済み |
| help | プレフィックスコマンドの usage は signature から型情報付きで組み立てる | poise が signature を持たないため引数列から組み立て、オプションの型名は取得できず "string" 固定になる | 方式限界 |
| shared/image | テキスト計測・描画位置は PIL（FreeType）の textbbox 基準 | ab_glyph の advance＋kerning で計測するためピクセル単位で一致せず、描画位置が最大で数ピクセルずれる（全画像系に影響） | 方式限界 |

## support 系

| 機能 | 原本の挙動 | Rust版の現状 | 分類 |
|---|---|---|---|
| support/automod | 投稿者のギルド権限で免除判定し、権限保持者は削除・タイムアウト対象にならない | 解消済み（BQ: メンバー権限→API→ロール表合成の順で判定） | 解消済み |
| support/autorole | 参加イベントでメンバー経由で常にロール表・Bot最上位ロールが引け、自動ロールを付与する | 解消済み（BQ: キャッシュが無い場合は API でロール表・Bot メンバーを引く） | 解消済み |
| support/errorhandler | コマンド／Cog 個別のエラーハンドラーがあればそちらが優先される | poise に相当機構が無く未実装で、全コマンド共通処理の文面になる | 方式限界 |
| support/errorhandler | 引数不足エラーでは不足した引数の名前を示す | poise のエラーが引数名を持たないため、コマンドの最初の必須引数名で代用し、複数引数では誤った名前が出ることがある | 方式限界 |
| support/guard（command_control） | AGOコマンド制限（BOT fixer ①）は各ルートの dispatch 入口すべてで執行される | 解消済み（BQ: general / game（start_game）/ vc の各 dispatch 入口にも執行を拡大。あわせて利用履歴 action_usage の記録も全ルートで開始） | 解消済み |
| support/luna_ai | 生成はストリーミング（SSE）で受け、応答時間（TTFT 等）を計測する | 解消済み（バッチ BU: HttpTransport にストリーミング基盤を追加し、deepai/kiosapi/sarashina を SSE 受信に切替。sarashina はキー・ローテーション＋429 フェイルオーバー、deepai は目録ベースのトークン予算も原本どおり。送信自体は原本どおり全文生成後に Webhook で一括） | 解消済み |
| support/luna_ai | リンク本文は ai_context の抽出（タイトル・本文テキスト）で文脈に入る | 解消済み（バッチ BU: general/ai の read_link を流用し、抽出規則を一本化） | 解消済み |
| support/luna_ai | PDF／DOCX 添付はテキスト抽出できればその内容を文脈に使う（抽出失敗時のみ本文のみで続行） | 解消済み（バッチ BU: general/ai の extract_pdf / extract_docx を流用） | 解消済み |
| support/luna_ai | 同梱アイコンアセットを Webhook アバターに使う | 解消済み（バッチ BU: 原本リポの Assets/luna_ai_icon.jpg.b64 を取り込み、.jpg 本体→b64 の順で読む。カスタムアイコン URL の取得結果は成功時のみキャッシュする規則も原本どおり） | 解消済み |
| support/luna_ai | RAG コーパスにはアクションレジストリ由来チャンクも含まれる | 解消済み（バッチ BU: quick の default_registry_specs からレジストリ由来チャンクを生成してコーパスへ追加） | 解消済み |
| support/panel | 利用履歴（action_usage）があるとき「よく使う／最近」履歴セレクトが出る | 解消済み（BQ: action_usage の記録・履歴セレクトを配線） | 解消済み |
| support/panel | ジャンルワープとショートカット登録ボタンがパネルに出る | 解消済み（BT: panel_warps 対応表を移植し、genre / action スコープのワープ行と「⭐ ショートカットに登録」「決定」ボタンを general / support 両パネルへ追加。着地は対象パネルへの差し替え、登録フローはパラメータ設定→名前モーダルまで実装） | 解消済み |
| support/panel | 再起動後は panel_recovery がパネルを復旧し、元の所有者のまま操作できる | 解消済み（BT: general / vc / game も状態台帳＋状態駆動ハンドラで操作を継続でき、状態が無ければ押した本人へ対象ルートのパネルを開き直す。Python 版 panel_recovery の実挙動も「新しいパネルを開き直す」であり、元の所有者の復元は行わない） | 解消済み |
| support/panel | パネルは Components V2（panel_v2 の見た目）で表示される | 解消済み（BO で CV2 化） | 解消済み |
| support/ops（terminal） | 擬似ターミナルは PTY 接続で、対話プロンプトのエコー等 PTY 前提の表示が出る | 解消済み（バッチ BU: libc::openpty で PTY 化し、読み取りは専用スレッドでポーリング、入力は master へ書き込む。開始メッセージの送信順も原本どおり spawn 後に変更） | 解消済み |
| support/ops（all_stats） | !all_stats のシステム値は psutil で取得し、プロジェクト構成は .py ファイルで数える | 解消済み（バッチ BU: CPU は /proc/stat の2回読み（0.5秒間隔）、メモリは psutil の定義式、ディスクは statvfs、Bot プロセス CPU は /proc/self/stat、OS 名は uname で取得。プロジェクト構成は .py ファイルツリーに戻し、経済プール欄とフッターアイコン・タイムスタンプも追加。バージョン行と読み込み済みモジュール行は Rust 版の実態表示を維持） | 解消済み |
| support/panels2（server_analytics／person_analysis） | 分析結果はヒートマップ・グラフ画像で表示される | 解消済み（バッチ BU: shared/analytics_image に Overview／Heatmap／人物カードの描画を移植し、名前・アバター解決つきで画像パネル表示。フォントが無い環境では従来のテキスト表へフォールバック。絵文字キーはカラー絵文字フォントが使えないため通常フォントのテキスト描画になる点のみ描画方式の差として残る） | 解消済み |
| support/panels2（earthquake） | 地震通知には地図画像が付く | 差分なし（原本でも map_render.render_map_png は v1 で常時 None を返す仕様で、地図は付かない。バッチ BU で投稿形式自体を原本どおり震度バッジ画像＋ Components V2 に統一済み） | 解消済み |
| support/panels2（quest／sns） | 通知メッセージは Components V2 で送られる | バッチ BW で修正済み（QuestNotifyMessage / SnsNotifyMessage と同じく Container（accent 色付き）＋TextDisplay＋MediaGallery＋Separator＋リンクボタンの Components V2 で送信。文面も原本形式に統一） | 解消済み |
| support/server_setup（welcome パネル） | 参加時パネルの game／music／help／money ボタンで該当パネルをその場で開く | 解消済み（BT: game／music／money も panel_open 共通入口で該当パネルを ephemeral で実際に開く。money は general の money ジャンル。開けない場合のみ従来の案内文） | 解消済み |
| support/panel_recovery | general／vc／help の常駐パネルも再起動後に復旧・再表示される | 解消済み（BT: general／vc の custom_id を Python 版どおり panel: 形式へ統一し、生存コレクタの有無を台帳で判定。状態がある再表示パネルは状態駆動で操作継続、状態が無ければ押した本人へ開き直す。game ハブも同じ仕組みで復旧する） | 解消済み |
| support/starboard | 転載 Embed の著者アイコンは display_avatar（ギルドアバター優先） | 解消済み（BQ: メンバーの face() を優先） | 解消済み |
| support/starboard | 自分票の除外のためリアクションしたユーザーを全件列挙して数える | 解消済み（BQ: 100件ページを最後まで回す全件列挙に変更） | 解消済み |
| support/stickyroles | 退出イベントで常にメンバーを受け取り、退出時のロールを保存して再参加時に復元する | 解消済み（BQ: キャッシュのメンバー表→API の順で引く） | 解消済み |
| support/tempvoice | 一時VCの作成処理はメンバーが引ける前提で進む | 解消済み（既にイベントのメンバー→API の順で解決していた。BQ で実物確認） | 解消済み |
| support/welcome | ウェルカムカードには参加者のアバター実画像が合成される | 解消済み（BQ: アバターを取得し円形マスクで合成） | 解消済み |
| support/welcome | フォント素材が配置されていればウェルカムカード画像が添付される | バッチ BW で素材を取り込み済み（assets/fonts 18書体＋ルート font.ttf を原本リポ deshihito/BOT から同梱）。フォント候補が常に見つかるためウェルカムカード画像が添付される | 解消済み |
| support/daily_report | 日報 DM には items／workshop 由来の行も含まれる | 解消済み（BQ: items / workshop を Arc 化し日報ドライバへ渡して行を追加） | 解消済み |
| support/public_ranking | Web /ranking には bump／up／rta とサーバーボードの行も DB から出る | 解消済み（BV: コイン行は BOT 自前 API 経由で users テーブルを balance 降順・上位50件、RTA は bump_rta_events をサービス9種×fast／slow で elapsed 方向に1000件×最大3ページ走査し代表記録化。取得は同期クライアントのため spawn_blocking で実行し、コイン取得失敗時は原本どおりその周期の書き出し自体をスキップ、RTA のボード単位失敗は空で続行。サーバーボードは原本どおりローカルの server_analytics 日次集計から構築し、在籍ギルドのみ・オプトアウト除外・guild_info は上位50件分だけキャッシュから引く。名前解決も user_names 相当（TTL 1時間キャッシュ→キャッシュ→fetch 最大25件→フォールバック表記）に是正し、updated_at は UTC isoformat に統一。API 未設定時は保存層のフォールバック方針どおりコイン=ウォレットファイル、RTA=data/rta.json の蓄積記録から組む） | 解消済み |
| support/quest | フィードが非JSON（RSS 2.0）の場合は RSS フォールバックで解釈して通知する | 解消済み（BQ: sns の parse_rss_feed を共用） | 解消済み |
| support/sns | 巡回送信が失敗した分は未読のまま残り、次回巡回で再送される | 解消済み（BQ: 送信成功分だけ seen へ追加し、失敗時はエラー文言を残して止める） | 解消済み |
| support/mod（guild_settings） | 設定は自前API経由の guild_settings が正で、Web ダッシュボード等で保存した設定が Bot に効く | 解消済み（BK の shared KV 遠隔バックエンドで接続済み。env BOT_API_BASE_URL / BOT_API_KEY 設定時に対象になり、未設定時はローカル。実接続の疎通確認は未実施） | 解消済み（実接続は要実機） |
