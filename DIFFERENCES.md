# DIFFERENCES.md — Python 原本との動作差分台帳（バッチ BL）

AGOBOT（Rust 移植版）と Python 原本（BOT main `0b5528a`）の間で、ユーザーに見える
動作差分を一覧化したもの。`src/` 配下の TODO・差分・代替・未配線コメント
（467 行 / 219 ファイル）とファイル冒頭コメントを全件抽出し、原本と照合した。

- 分類: **修正可能**（コードだけで直せる）/ **要素材**（フォント・画像・データ等の
  素材が要る）/ **要実機**（Discord 実機・実 DB・外部サービスでの確認が要る）/
  **方式限界**（Discord API やライブラリ方式の制約で同一にはできない）
- 内部実装だけの差分（ユーザーに見える挙動が変わらないもの）は対象外とした
  （対象外の内訳: general 領域46件、support 領域79件、vc＋logic/game 領域16件）。
- 「本バッチで修正済み」とある項目はバッチ BL（port/compat-games）で原本挙動に
  合わせたもの。
- 2026-12-05 のバッチ BQ（port/compat-general）で general / support 領域の
  「修正可能」項目を消化し、BM / BN / BO で解消済みだった項目も現状欄を
  更新した。「解消済み」とある行が対象。残る主な項目は quick / shortcuts の
  実行委譲（ShortcutMessageInteraction 相当の抽象待ち）、luna_ai の
  ストリーミング等、ops の PTY・all_stats、panels2 の分析画像・地震地図、
  server_setup のパネルボタン、public_ranking の DB 由来行。

## ゲーム系

| 機能 | 原本の挙動 | Rust版の現状 | 分類 |
|---|---|---|---|
| doubt（ダウト） | ロビー最大99人。手番タイマー無し（本人が出すまで待つ）。手札セレクトは25枚×最大5行に分割し待ち時間180秒。勝者は party_ranking に記録 | 本バッチで修正済み（99人・タイマー撤去・分割セレクト180秒・記録追加）。場の山の画像表示のみ未配線でテキスト表示 | 要素材 |
| uno | ロビー最大99人 | 本バッチで修正済み（99人） | 修正可能 |
| liardice（ライアーダイス） | 宣言 View の60秒のみ。時間切れの自動チャレンジは無い | 本バッチで修正済み（180秒自動チャレンジを撤去、宣言モーダル60秒） | 修正可能 |
| mendou | 無操作で終了しない。PassView 60秒 | 本バッチで修正済み（300秒無操作終了を撤去、60秒） | 修正可能 |
| koikoi（こいこい） | 手番120秒、時間切れは CPU ロジックが代行する。手札 View 55秒、盤面パネル150秒 | 本バッチで修正済み（120秒・55秒・150秒）。対人戦での時間切れ代行は未再現 | 修正可能 |
| codenames | 盤面パネルは無期限。無操作終了なし | 本バッチで修正済み（900秒の無操作終了を撤去） | 修正可能 |
| babanuki（ババ抜き） | 手番30秒、時間切れは d1 代打ち（失敗時ランダム引き）。引く位置は位置ごとのボタン。終了時に勝者を記録（人間2人以上・勝者≠Bot） | 本バッチで修正済み（30秒・ランダム引きフォールバック・記録追加）。引く位置はセレクト＋ページング（25件制限のため）。d1 代打ち本体は未配線 | 修正可能（d1 は要実機） |
| daifugo（大富豪） | 終了文面は結果行の列挙＋自動終了時の前置文＋人間2人未満の注記。条件を満たせば勝者を記録 | 本バッチで修正済み（文面と記録を原本形式に統一） | 修正可能 |
| 復旧セッション（shinkei/gomoku/connect4/othello） | 再起動で復旧した対局も通常対局と同じ手番タイマーで進む | 本バッチで修正済み（復旧セッションにも手番タイマーを実装。shinkei 30秒で手番スキップ・連続時間切れで終了、gomoku/connect4 60秒でランダム着手、othello 60秒でパス扱い） | 修正可能 |
| shinkei（神経衰弱） | 時間切れは d1 代打ち（core/autoplay、失敗時はフォールバック） | 時間切れは手番スキップのまま（通常・復旧とも）。d1 連携は未実装 | 修正可能（d1 は要実機） |
| hoshi（星取り） | フェーズパネルの期限が切れるとボタンが押せなくなり進行不能になる | 期限切れでも新しいパネルを出し直して継続できる（原本の詰み挙動は再現していない） | 修正可能（再現の是非は要判断） |
| shogi（将棋） | 打ち筋は盤面のボタンで入力する | 座標入力モーダルで代用する | 方式限界 |
| wordwolf（ワードウルフ） | チャレンジはメンションで指名する。1分ごとに残り時間と未送信者を告知する | チャレンジはセレクト指名。告知は節目のみ | 修正可能 |
| hub（ゲームハブのオプション） | daifugo のルール選択・koikoi のモード・wordwolf のお題リストがロビー設定に反映される | 該当オプションが未反映（募集は出るが設定が効かない） | 修正可能 |
| jinrou（人狼） | 強制終了ボタンは即時終了する。実況ログは時系列順 | 強制終了は次のステップ境界で効く。実況ログの並びが一部入れ替わる | 修正可能 |
| gambling（ギャンブル） | 所持アイテムの効果が賭けに反映される | アイテム効果の一部が未反映 | 修正可能 |
| bingo | カード・全体盤は画像で表示する | 解消済み（BM で全体盤・カードを PNG 化） | 解消済み |
| sudoku | デイリー問題は日付シード（SHA-256 ベース）から `random.Random` で決定的に生成され、その日の問題は固定 | daily_seed の値は一致するが RNG 実装が異なるため、その日に出るデイリー問題自体が Python 版とは別物になる | 方式限界 |
| insider | お題当て判定の正規化は unicodedata の NFKC で、互換文字や一部の分解も変換される | 自前の近似 NFKC（全角英数→半角・半角カナ→全角カナ・濁点／半濁点合成のみ）で互換文字・一部の分解は未対応のため、それらを含む回答の正解判定が変わりうる | 修正可能 |
| justone | ヒントの重複判定と回答判定の正規化は unicodedata の NFKC | 自前の近似 NFKC で互換文字・一部の分解は未対応のため、それらを含むヒントの重複消去と回答判定が変わりうる | 修正可能 |
| liequiz | 嘘の答えと本物の一致判定の正規化は unicodedata の NFKC | 自前の近似 NFKC で互換文字・一部の分解は未対応のため、それらを含む提出の「本物と一致」判定が変わりうる | 修正可能 |

## VC 系

| 機能 | 原本の挙動 | Rust版の現状 | 分類 |
|---|---|---|---|
| vc/music | `/music` の speed（再生速度）・eq・spatial（立体音響）・files（音声ファイルID一覧）が ffmpeg フィルタ／HRTF／DB 連携で動作する | BN で speed・eq・files を実装し解消済み。spatial は状態・パネル・引数検証までで、音響 DSP 本体は未実装 | 方式限界（一部解消） |
| vc/music | Spotify プレイリストの URL を渡すと展開して全曲をキューへ投入する | 未配線で「Spotify プレイリストの展開は Rust 版ではまだ利用できません。」と返る（YouTube／SoundCloud のプレイリスト展開は対応） | 修正可能 |
| vc/music | 再生履歴は `data/music_history.json` に永続化され、Bot 再起動後も残る | 履歴はメモリ上のみで、再起動で消える | 修正可能 |
| vc/music | Bot 再起動時、スナップショットから再生状態（キュー等）を、人が残っている VC へ通知なしで自動復旧する | restore 未配線で、再起動すると再生は止まったままになる | 修正可能 |
| vc/voice（/vc パネル） | パネルは timeout=None の永続 View で、時間が経っても操作できる | コレクタ方式で制限時間 900 秒を過ぎるとパネルのボタン／セレクトが使えなくなる | 修正可能 |
| vc/voice（/vc パネル） | パネルから music_search（楽曲検索・追加）／tts_say／tts_config を実行できる | この3操作はパネル経由では未配線で「その操作は Rust 版ではまだ利用できません。」と返る（スラッシュコマンドの引数版は動作する） | 修正可能 |
| vc/tts | say／settings はモーダルで入力する | 解消済み（BN でモーダル化） | 解消済み |
| vc/tts | tts.quest の API キーが Python 版に内蔵され、常にキー付きで合成 API を呼ぶ | 環境変数 `TTS_QUEST_API_KEY` が無ければキー無しで呼ぶため、キー無し時の制限・可否の範囲で挙動が変わりうる | 要実機 |
| vc/auto_start | 新規セッション時に各機能の `_xxx_impl` を実行し、開始メッセージをまとめて中継投稿する | 状態レベルで開始し、まとめの通知を1件だけ出す（開始メッセージの中継形式が異なる） | 修正可能 |
| vc/auto_start | music_panel の自動開始ではミュージックパネル本体を出す | パネル本体ではなく案内メッセージを出す | 修正可能 |
| vc/globalvc | テキスト中継は Webhook で投稿者名・アバターを再現して投稿する | 解消済み（BN で Webhook 方式へ移行） | 解消済み |
| vc/globalvc | Bot 再起動後は restore.py が保存済みの参加状態からルーム接続を自動復旧する | 復旧は未配線（参加状態の保存と gvc_auto_connect の発動のみ） | 修正可能 |
| vc/karaoke | ASR はローカル Vosk モデルで、API キー不要（モデルがあれば開始できる）。認識結果で歌詞一致率を採点する | Sarashina ASR を使うためキー未設定時は開始自体できず、認識・採点結果も ASR エンジン差で変わりうる | 方式限界 |
| vc/karaoke | 字幕・結果は Webhook「Karaoke-Lyrics」から字幕風に投稿する | 通常メッセージで投稿する | 修正可能 |
| vc/karaoke・vc/rec・vc/transcription・vc/voicechanger・vc/echo（vc_feature_restore） | Bot 再起動後、人が VC に残っていれば、保存した設定で各機能のセッションを新規に再開する | 再起動復旧は全て未配線で、再起動すると各機能は停止したままになる | 修正可能 |
| vc/saito | マッチ開始時に参加メンバー一覧の画像カードを送る | カード画像ではなくテキストで代替する | 修正可能 |
| vc/saito | 音声は Opus パケットをそのまま相手サーバーへ転送する | Songbird の復号済み PCM をミックスして転送するため、音質・遅延が変わりうる | 方式限界 |
| vc/radio | ストリーム切断時は FFmpeg の `-reconnect 1 -reconnect_streamed 1 -reconnect_delay_max 5` が一次復旧する | Songbird の HttpRequest に相当オプションが無く、スーパーバイザーのバックオフ再接続のみで復帰する（復帰が遅れうる） | 方式限界 |
| vc/radio | スーパーバイザーが全ギルドの設定を走査するため、Bot 再起動直後から 24/7 ラジオの復帰が始まる | このプロセスで一度ラジオ状態に触れたギルドだけが監視対象で、そのギルドで最初にラジオへ触れるまで復帰しない | 修正可能 |
| vc/rec | 録音開始時に、開始者のメンションと「ボイスチャンネル **○○** の音声が録音されます（最長N分）。録音されたくない人は退出してください。」を含む告知を全員に見えるメッセージで投稿する | `_announce_recording` 相当は未配線で、開始メッセージ（チャンネル名と最長分数のみ）で告知する。開始者メンションと退出の注意書きが無い | 修正可能 |
| vc/transcription | Sarashina のキーは複数キー規約で集められ、HTTP 429 のときは予備キーへ切り替えて同じリクエストを再試行する | 先頭キーだけを使う簡略版で、429 時に予備キーへ切り替わらない | 修正可能 |
| vc/transcription | 発話中判定は discord.py の speaking 状態を使う | Songbird の VoiceTick に現れた話者を「発話中」として渡すため、発話の区切り方・投稿単位が変わりうる | 方式限界 |
| vc/transcription（logic） | scipy がある環境では resample_poly で 48kHz→16kHz 変換して ASR へ送る | resample_poly が無い環境向けのフォールバック経路を移植したため、resample_poly 環境とは波形が完全一致せず、認識結果が変わりうる | 修正可能 |
| vc/karaoke（logic） | 歌詞整形 clean_text は Python の `\w`（Unicode 単語文字）で判定する | Rust の char 分類との差で、特殊な記号・文字では整形結果がずれ、採点が変わりうる | 修正可能 |
| vc/trigger | 登録音声は EnCodec（6kbps）で圧縮保存され、登録済みの `.ecdc` ファイルがそのまま再生される | WAV のまま保存する形式に変わり、Python 版で登録した既存の `.ecdc` ファイルは Rust 版では再生できない | 方式限界 |
| vc/trigger | トリガー音声は共有ミキサーへ "trigger" ソースとして重ねて再生され、音楽再生中でも同時に鳴る | Songbird の通常トラックとして再生するため、音楽再生中はキューの都合で重ならない場合がある | 方式限界 |
| vc（パネル全般） | パネルは Components V2 で表示する | BO で主要パネルは CV2 化済み。未変換のパネルが残る | 方式限界（一部解消） |

## general 系

| 機能 | 原本の挙動 | Rust版の現状 | 分類 |
|---|---|---|---|
| general/ai | 数式を含む回答は matplotlib の PNG 画像を添付して表示する | 解消済み（BN の ai_math で PNG 画像化）。自前 mathtext サブセットのため matplotlib とピクセル単位では一致しない | 方式限界（残差分） |
| general/ai | PDF / DOCX 添付は pypdf / python-docx でテキスト抽出して AI に渡す | 解消済み（BN で抽出を実装）。改行位置等が完全一致しない場合がある | 解消済み |
| general/ai | リンク本文は charset 推定を行って読み取る | 解消済み（BQ: encoding_rs で候補順に厳密デコード） | 解消済み |
| general/bg_cutout | 結果レコードは bot_kv（遠隔バックエンド含む）経由で Web から Bot へ渡り、30秒ポーリングで発行元チャンネルへ投稿される | KvStore に遠隔バックエンドが注入されておらず、現状はローカルファイル（bot_kv.json）が受け渡し媒体。Web が自前 API 経由で書く運用では結果が届かない可能性がある | 要実機 |
| general/commentgacha | 抽選窓はピボットの直後50件（古い側から） | 解消済み（BQ: discord.py の after 意味論を実物確認し、単発取得＋ID昇順整列で同じ窓集合に） | 解消済み |
| general/commentgacha | BOT fixer のコマンド制限（モード判定＋レート制限＋管理者バイパス）が効く | 解消済み（BQ: 共通 guard_message へ委譲） | 解消済み |
| general/commentgacha | 再投稿時のアバターは投稿者の表示アバター（ギルドアバター優先） | 解消済み（BQ: ギルドメンバーの face() 優先） | 解消済み |
| general/commentgacha | チャンネル指定は #名前 でも解決できる | 解消済み（BQ: キャッシュが無い場合は API でチャンネル表・スレッドを引く） | 解消済み |
| general/exp | レベルアップ通知はレベルアップカード画像付き | 解消済み（BM でカード画像化）。ユーザー別テーマ（KV levelup_card_prefs）の取得配線が無く常時 default テーマなのは残差分 | 解消済み（残差分あり） |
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
| general/meme | フォントが見つからない場合は PIL の load_default フォールバックで生成を続ける | フォントが1つも見つからない場合は生成エラーになる | 要素材 |
| general/miq | カラー絵文字は Noto Color Emoji のビットマップフォントで描画される | ab_glyph では描けないため、描けない単位は落とす（カラー絵文字が画像から消える） | 要素材 |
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
| general/pay | 送金完了通知は coin_embed の画像付きで表示する | 解消済み（BQ: coin_embed を実装）。Assets/COIN.png 素材がリポ未配置のため、素材がある環境でのみサムネイルが付く | 解消済み（一部要素材） |
| general/quick | 選んだアクションは root ごとの既存 dispatch へ委譲されてそのまま実行される | 実行委譲は未接続のまま。各 dispatch が ComponentInteraction 前提のため、Python 版 ShortcutMessageInteraction 相当の抽象の新設が前提条件（BQ で切り分け済み） | 修正可能 |
| general/quick | レジストリには general / vc / game / support / help の全 root のアクションが含まれ、候補に出る | 解消済み（BQ: game / support の供給元を接続） | 解消済み |
| general/role_shop | カタログは role_shop_panel_png の画像で表示する | 解消済み（BM で PNG 化） | 解消済み |
| general/role_shop | 10分ごとの定期スイープ（sweep_loop）で期限切れロールが自動で外れる | 解消済み（BQ: 起動時スイープ＋600秒間隔ループを登録） | 解消済み |
| general/seizon | ランキング盤面・時間帯分析グラフは PNG で表示する | 解消済み（BQ: 高度ランキング盤面と時間帯グラフを PNG 化） | 解消済み |
| general/seizon | on_presence_update でオンライン状態の変化も活動として記録し、高度・分析に反映する | 解消済み（BQ: PresenceUpdate フックから記録）。Discord 開発者ポータルで Presence Intent の有効化が必要 | 解消済み（要ポータル設定） |
| general/server_ranking | 盤面は PNG（board.py）で、サーバーアイコン付きで表示する | 解消済み（盤面 PNG は実装済みだった。BQ で実物確認） | 解消済み |
| general/server_ranking | サーバー分析の収集（メッセージ/VC の記録）が常時走り、ランキングにデータが貯まる | 解消済み（support runtime が同じ server_analytics.json へ記録。BQ で実物確認） | 解消済み |
| general/shortcuts | 登録したトリガーメッセージを送るとショートカットが実行される | 実行委譲先（dispatch 群）が未接続のため、一致しても実行されず何も起きない | 修正可能 |
| general/story54 | 54字ぴったりなら原稿用紙風 PNG を公開投稿する | 解消済み（BQ: 原稿用紙風 PNG を移植） | 解消済み |
| general/translation | 再投稿時のアバターは display_avatar（ギルドアバター優先） | 解消済み（BQ: メンバー取得で face() を優先） | 解消済み |
| general/translation | 設定パネルは /general 本体の V2 パネルで表示する | ephemeral の Embed＋セレクト/ボタンで代替 | 方式限界 |
| general/weather | 予報はカード PNG 画像（render_forecast_png、定時投稿の全国天気は render_national_png）で出す | 解消済み（BM でカード画像化） | 解消済み |
| general/workshop | パネルは workshop_panel_png / craft_panel_png の画像付きで表示する | 解消済み（BQ: 両パネルを PNG 化） | 解消済み |
| general/workshop | 合成するとクランへ貢献ポイント（clan.award_points）が入る | 解消済み（BQ: 合成成功時に award_points を接続） | 解消済み |
| general/judgement | 分類はローカルライブラリ Needle（重み needle3.cact をローカル実行）で行う | Needle を Rust から呼べないため、HTTP 経由の LLM 分類に置換済み（スキーマは原本どおりプロンプト化）。分類結果が原本と一致する保証はない | 方式限界 |
| general/ai_ui | AI 既定モデル／思考強度のパネルは Components V2 で表示する | Embed＋セレクト/ボタンで代替 | 方式限界 |
| general/optout | オプトアウト設定パネルは Components V2 で表示する | Embed＋ボタンで代替 | 方式限界 |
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
| support/luna_ai | 生成はストリーミング送信され、返信が逐次表示される | 非ストリーミングで、全文生成後にまとめて送信される | 修正可能 |
| support/luna_ai | リンク本文は ai_context の抽出（タイトル・本文テキスト）で文脈に入る | 簡易実装（タイトル＋タグ除去）で抽出が粗く、返信内容が変わり得る | 修正可能 |
| support/luna_ai | PDF／DOCX 添付はテキスト抽出できればその内容を文脈に使う（抽出失敗時のみ本文のみで続行） | PDF／DOCX 抽出が未移植で、読み取れる添付でも内容が常に無視され本文のみで続行する | 修正可能 |
| support/luna_ai | 同梱アイコンアセットを Webhook アバターに使う | アイコンアセットが未配置で、カスタムアイコン URL が引けた場合だけアバターが付く | 要素材 |
| support/luna_ai | RAG コーパスにはアクションレジストリ由来チャンクも含まれる | ゲームガイド＋コマンド体系の静的チャンクのみで、レジストリ由来の知識で答えられない | 修正可能 |
| support/panel | 利用履歴（action_usage）があるとき「よく使う／最近」履歴セレクトが出る | 解消済み（BQ: action_usage の記録・履歴セレクトを配線） | 解消済み |
| support/panel | ジャンルワープとショートカット登録ボタンがパネルに出る | 他ルートパネル・general 側ショートカットの配線待ちでボタンを出さない | 修正可能 |
| support/panel | 再起動後は panel_recovery がパネルを復旧し、元の所有者のまま操作できる | 一部解消（BQ: help は押した本人へ新しいパネルを ephemeral で開き直す再表示を実装。support は状態再作成で操作継続可能だが所有者は最初の操作者になる。なお Python 版 panel_recovery の実挙動も「新しいパネルを開き直す」であり、元の所有者の復元は行わない） | 修正可能（一部解消） |
| support/panel | パネルは Components V2（panel_v2 の見た目）で表示される | 解消済み（BO で CV2 化） | 解消済み |
| support/ops（terminal） | 擬似ターミナルは PTY 接続で、対話プロンプトのエコー等 PTY 前提の表示が出る | パイプ接続で代替し、PTY 前提の表示は再現しない（逐次表示・スレッド内入力・cancel は同じ） | 修正可能 |
| support/ops（all_stats） | !all_stats のシステム値は psutil で取得し、プロジェクト構成は .py ファイルで数える | /proc と std で集め（取れない項目は 0／不明）、プロジェクト構成は .rs ファイルで数えるため表示値が異なる | 修正可能 |
| support/panels2（server_analytics／person_analysis） | 分析結果はヒートマップ・グラフ画像で表示される | 画像はテキスト表で代替される | 修正可能 |
| support/panels2（earthquake） | 地震通知には地図画像が付く | 地図画像は付けず Embed のみ | 修正可能 |
| support/panels2（quest／sns） | 通知メッセージは Components V2 で送られる | Embed＋リンクボタンで送られる | 方式限界 |
| support/server_setup（welcome パネル） | 参加時パネルの game／music／help／money ボタンで該当パネルをその場で開く | 一部解消（BQ: help は概要パネルを実際に開く。game／music／money は起動が poise コマンド文脈に結びつくため案内文のまま） | 修正可能（一部解消） |
| support/panel_recovery | general／vc／help の常駐パネルも再起動後に復旧・再表示される | 一部解消（BQ: help は再表示フォールバックを実装。general／vc のパネルはコレクタ方式で panel: 始まりの custom_id 自体を出さないため、再起動後の旧パネルは応答しないまま） | 修正可能（一部解消） |
| support/starboard | 転載 Embed の著者アイコンは display_avatar（ギルドアバター優先） | 解消済み（BQ: メンバーの face() を優先） | 解消済み |
| support/starboard | 自分票の除外のためリアクションしたユーザーを全件列挙して数える | 解消済み（BQ: 100件ページを最後まで回す全件列挙に変更） | 解消済み |
| support/stickyroles | 退出イベントで常にメンバーを受け取り、退出時のロールを保存して再参加時に復元する | 解消済み（BQ: キャッシュのメンバー表→API の順で引く） | 解消済み |
| support/tempvoice | 一時VCの作成処理はメンバーが引ける前提で進む | 解消済み（既にイベントのメンバー→API の順で解決していた。BQ で実物確認） | 解消済み |
| support/welcome | ウェルカムカードには参加者のアバター実画像が合成される | 解消済み（BQ: アバターを取得し円形マスクで合成） | 解消済み |
| support/welcome | フォント素材が配置されていればウェルカムカード画像が添付される | フォント候補（assets/fonts 配下等）が見つからなければカードなしで Embed のみ送る | 要素材 |
| support/daily_report | 日報 DM には items／workshop 由来の行も含まれる | 解消済み（BQ: items / workshop を Arc 化し日報ドライバへ渡して行を追加） | 解消済み |
| support/public_ranking | Web /ranking には bump／up／rta とサーバーボードの行も DB から出る | データ源がローカルの EXP／ウォレットのみで、bump／up／rta とサーバーボードは空で出る | 修正可能 |
| support/quest | フィードが非JSON（RSS 2.0）の場合は RSS フォールバックで解釈して通知する | 解消済み（BQ: sns の parse_rss_feed を共用） | 解消済み |
| support/sns | 巡回送信が失敗した分は未読のまま残り、次回巡回で再送される | 解消済み（BQ: 送信成功分だけ seen へ追加し、失敗時はエラー文言を残して止める） | 解消済み |
| support/mod（guild_settings） | 設定は自前API経由の guild_settings が正で、Web ダッシュボード等で保存した設定が Bot に効く | 解消済み（BK の shared KV 遠隔バックエンドで接続済み。env BOT_API_BASE_URL / BOT_API_KEY 設定時に対象になり、未設定時はローカル。実接続の疎通確認は未実施） | 解消済み（実接続は要実機） |
