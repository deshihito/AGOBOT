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

## ゲーム系

| 機能 | 原本の挙動 | Rust版の現状 | 分類 |
|---|---|---|---|
| doubt（ダウト） | ロビー最大99人。手番タイマー無し（本人が出すまで待つ）。手札セレクトは25枚×最大5行に分割し待ち時間180秒。勝者は party_ranking に記録 | 本バッチで修正済み（99人・タイマー撤去・分割セレクト180秒・記録追加）。場の山の画像表示のみ未配線でテキスト表示 | 要素材 |
| uno | ロビー最大99人 | 本バッチで修正済み（99人） | 修正可能 |
| liardice（ライアーダイス） | 宣言 View の60秒のみ。時間切れの自動チャレンジは無い | 本バッチで修正済み（180秒自動チャレンジを撤去、宣言モーダル60秒） | 修正可能 |
| mendou | 無操作で終了しない。PassView 60秒 | 本バッチで修正済み（300秒無操作終了を撤去、60秒） | 修正可能 |
| koikoi（こいこい） | 手番120秒、時間切れは CPU ロジックが代行する。手札 View 55秒、盤面パネル150秒 | 本バッチで修正済み（120秒・55秒・150秒）。バッチ BS で追加修正（時間切れ通知を原本形式の別メッセージに分離、ハブのモード反映は hub 行を参照） | 修正可能 |
| codenames | 盤面パネルは無期限。無操作終了なし | 本バッチで修正済み（900秒の無操作終了を撤去） | 修正可能 |
| babanuki（ババ抜き） | 手番30秒、時間切れは d1 代打ち（失敗時ランダム引き）。引く位置は位置ごとのボタン。終了時に勝者を記録（人間2人以上・勝者≠Bot） | 本バッチで修正済み（30秒・ランダム引きフォールバック・記録追加）。引く位置はセレクト＋ページング（25件制限のため）。バッチ BS で d1 代打ち本体も配線済み（接続コードまで実装、実疎通は未実施） | 修正可能（d1 は要実機） |
| daifugo（大富豪） | 終了文面は結果行の列挙＋自動終了時の前置文＋人間2人未満の注記。条件を満たせば勝者を記録 | 本バッチで修正済み（文面と記録を原本形式に統一） | 修正可能 |
| 復旧セッション（shinkei/gomoku/connect4/othello） | 再起動で復旧した対局も通常対局と同じ手番タイマーで進む | 本バッチで修正済み（復旧セッションにも手番タイマーを実装。shinkei 30秒で手番スキップ・連続時間切れで終了、gomoku/connect4 60秒でランダム着手、othello 60秒でパス扱い） | 修正可能 |
| shinkei（神経衰弱） | 時間切れは d1 代打ち（core/autoplay、失敗時はフォールバック） | バッチ BS で修正済み（通常対局・復旧セッションとも d1 代打ちを配線。オフ・不発時は原本どおり手番スキップ。接続コードまで実装、実疎通は未実施） | 修正可能（d1 は要実機） |
| hoshi（星取り） | フェーズパネルの期限が切れるとボタンが押せなくなり進行不能になる | 期限切れでも新しいパネルを出し直して継続できる（原本の詰み挙動は再現していない） | 修正可能（再現の是非は要判断） |
| shogi（将棋） | 打ち筋は盤面のボタンで入力する | 座標入力モーダルで代用する | 方式限界 |
| wordwolf（ワードウルフ） | チャレンジはメンションで指名する。60秒ごとに経過報告（残り時間・チャレンジ残り・生存者）を告知する | バッチ BS で修正済み（チャットメンション方式に書き換え、notice 方式の告知・60秒ごとの経過報告・ワード確認パネル（CV2）・判定/結果の文面を原本どおりに。ロビーは最大99人） | 修正可能 |
| hub（ゲームハブのオプション） | daifugo のルール選択・koikoi のモード・wordwolf のお題リストがロビー設定に反映される | バッチ BS で修正済み（daifugo の 8切り/スペ3返し（ロビー備考にも表示）、koikoi の CPU モード即時開始（難易度は原本でも未使用のため受け取るだけ）、wordwolf のワードリストを反映） | 修正可能 |
| jinrou（人狼） | 強制終了ボタンは即時終了する。実況ログは時系列順 | バッチ BS で修正済み（force_end で即時に終了状態へ倒し、各フェーズの待ちスライスを最大2秒に短縮。夜の実況ログは night_actions の挿入順（IndexMap 化）で出力。終了メッセージも原本文面に統一） | 修正可能 |
| gambling（ギャンブル） | 所持アイテムの効果が賭けに反映される | バッチ BS で修正済み（スロットのお祓い棒（6の重み抑制）・没収ガード（消費してペナルティ変換）・悪魔的な報酬（25%で没収額の2倍をバンクロールから支払い）を items ストアへ配線） | 修正可能 |
| bingo | カード・全体盤は画像で表示する | バッチ BM で修正済み（カード・全体盤とも PNG 画像で表示） | 修正可能 |
| sudoku | デイリー問題は日付シード（SHA-256 ベース）から `random.Random` で決定的に生成され、その日の問題は固定 | daily_seed の値は一致するが RNG 実装が異なるため、その日に出るデイリー問題自体が Python 版とは別物になる | 方式限界 |
| insider | お題当て判定の正規化は unicodedata の NFKC で、互換文字や一部の分解も変換される | バッチ BS で修正済み（unicode-normalization クレートの本物 NFKC に置換） | 修正可能 |
| justone | ヒントの重複判定と回答判定の正規化は unicodedata の NFKC | バッチ BS で修正済み（unicode-normalization クレートの本物 NFKC に置換） | 修正可能 |
| liequiz | 嘘の答えと本物の一致判定の正規化は unicodedata の NFKC | バッチ BS で修正済み（unicode-normalization クレートの本物 NFKC に置換） | 修正可能 |

## VC 系

| 機能 | 原本の挙動 | Rust版の現状 | 分類 |
|---|---|---|---|
| vc/music | `/music` の speed（再生速度）・eq・spatial（立体音響）・files（音声ファイルID一覧）が ffmpeg フィルタ／HRTF／DB 連携で動作する | speed／eq／files はバッチ BN で実装済み。spatial は状態・パネル・eq='spatial' の保持まで実装済みで、再生音声への立体音響 DSP 本体（spatial.py の WFS/FDN 処理）のみ未移植 | 方式限界（DSP 本体のみ） |
| vc/music | Spotify プレイリストの URL を渡すと展開して全曲をキューへ投入する | バッチ BR で修正済み（認証不要の embed スクレイピングで曲目を取得し、原本どおり ytsearch1 変換・上限50件・ステータス文言でキューへ投入） | 修正可能 |
| vc/music | 再生履歴は `data/music_history.json` に永続化され、Bot 再起動後も残る | バッチ BR で修正済み（原本形式で永続化し、5件／10秒のフラッシュ判定で書き出す） | 修正可能 |
| vc/music | Bot 再起動時、スナップショットから再生状態（キュー等）を、人が残っている VC へ通知なしで自動復旧する | バッチ BR で修正済み（節目保存＋30秒定期保存、起動時に復旧）。保存済みパネルへの View 再装着はコレクタ方式のため未再現（パネル参照の保存のみ） | 修正可能 |
| vc/voice（/vc パネル） | パネルは timeout=None の永続 View で、時間が経っても操作できる | バッチ BR で修正済み（コレクタの制限時間を撤去し無期限化） | 修正可能 |
| vc/voice（/vc パネル） | パネルから music_search（楽曲検索・追加）／tts_say／tts_config を実行できる | バッチ BR で修正済み（music_search を配線し、再生開始まで music 側へ委ねる。tts_say／tts_config は配線済みだったことを確認） | 修正可能 |
| vc/tts | say／settings はモーダルで入力する | バッチ BN で修正済み（モーダル方式） | 修正可能 |
| vc/tts | tts.quest の API キーが Python 版に内蔵され、常にキー付きで合成 API を呼ぶ | 環境変数 `TTS_QUEST_API_KEY` が無ければキー無しで呼ぶため、キー無し時の制限・可否の範囲で挙動が変わりうる | 要実機 |
| vc/auto_start | 新規セッション時に各機能の `_xxx_impl` を実行し、開始メッセージをまとめて中継投稿する | バッチ BR でまとめ中継の形式（成功行・失敗行の Embed 中継、失敗理由の整形、排他／無人ガード）は原本に合わせた。各機能の開始は poise Context の構造上 `_xxx_impl` 直呼びができず、serenity レベルの等価な開始処理を実行する | 方式限界（開始呼び出しの形のみ） |
| vc/auto_start | music_panel の自動開始ではミュージックパネル本体を出す | 未解消。パネル駆動（pause／skip 等の impl 群）が poise Context 前提のため serenity レベルで呼べる投稿関数が無く、バッチ BR で案内メッセージ＋まとめ通知に失敗理由を出す形へ是正したのみ。本体投稿は music パネル駆動の serenity 化が前提 | 修正可能 |
| vc/globalvc | テキスト中継は Webhook で投稿者名・アバターを再現して投稿する | バッチ BN で修正済み（Webhook 中継） | 修正可能 |
| vc/globalvc | Bot 再起動後は restore.py が保存済みの参加状態からルーム接続を自動復旧する | バッチ BR で修正済み（参加詳細を保存し、起動時にルーム接続を自動復旧。通知は送らない） | 修正可能 |
| vc/karaoke | ASR はローカル Vosk モデルで、API キー不要（モデルがあれば開始できる）。認識結果で歌詞一致率を採点する | Sarashina ASR を使うためキー未設定時は開始自体できず、認識・採点結果も ASR エンジン差で変わりうる。Vosk はネイティブ libvosk とモデル素材が前提で、現行の Rust スタックには無いため再現不可 | 方式限界 |
| vc/karaoke | 字幕・結果は Webhook「Karaoke-Lyrics」から字幕風に投稿する | バッチ BR で修正済み（Webhook「Karaoke-Lyrics」を find-or-create し、原本形式で字幕投稿する） | 修正可能 |
| vc/karaoke・vc/rec・vc/transcription・vc/voicechanger・vc/echo（vc_feature_restore） | Bot 再起動後、人が VC に残っていれば、保存した設定で各機能のセッションを新規に再開する | バッチ BR で修正済み（5機能ともスナップショット保存＋起動時再開を配線し、接続の全解放時にもクリアする）。なお echo は Python 原本に restore.py が無く、共通形式で新規実装した（原本に無い挙動の追加） | 修正可能 |
| vc/saito | マッチ開始時に参加メンバー一覧の画像カードを送る | バッチ BR で修正済み（match_image 準拠のカード画像を両サーバーへ送信）。「参加メンバーを表示」ボタンで出す参加者ボードのみ未実装 | 修正可能 |
| vc/saito | 音声は Opus パケットをそのまま相手サーバーへ転送する | Songbird の復号済み PCM をミックスして転送するため、音質・遅延が変わりうる | 方式限界 |
| vc/radio | ストリーム切断時は FFmpeg の `-reconnect 1 -reconnect_streamed 1 -reconnect_delay_max 5` が一次復旧する | バッチ BR で修正済み（FFmpeg 子プロセス入力に原本の再接続オプションを付けて一次復旧させ、プロセス終了時はスーパーバイザーが引き継ぐ。ffmpeg が無い環境では HttpRequest にフォールバック） | 修正可能 |
| vc/radio | スーパーバイザーが全ギルドの設定を走査するため、Bot 再起動直後から 24/7 ラジオの復帰が始まる | バッチ BR で修正済み（監視対象を実行状態のあるギルド ∪ radio 設定を持つ全ギルドにし、起動直後から復帰が始まる） | 修正可能 |
| vc/rec | 録音開始時に、開始者のメンションと「ボイスチャンネル **○○** の音声が録音されます（最長N分）。録音されたくない人は退出してください。」を含む告知を全員に見えるメッセージで投稿する | バッチ BR で修正済み（開始者メンション＋原本文面の告知を全員可視で投稿。原本に追加の告知挙動は無かった） | 修正可能 |
| vc/transcription | Sarashina のキーは複数キー規約で集められ、HTTP 429 のときは予備キーへ切り替えて同じリクエストを再試行する | バッチ BR で修正済み（429 のときだけ予備キーへ切り替え、Retry-After を尊重してクールダウン。karaoke の ASR も同じ経路で対応） | 修正可能 |
| vc/transcription | 発話中判定は discord.py の speaking 状態を使う | Songbird の VoiceTick に現れた話者を「発話中」として渡すため、発話の区切り方・投稿単位が変わりうる。受信基盤が VoiceTick ベースの復号済み音声で組み立てられており、speaking イベント駆動への置き換えは基盤の作り替えになる | 方式限界 |
| vc/transcription（logic） | scipy がある環境では resample_poly で 48kHz→16kHz 変換して ASR へ送る | バッチ BR で修正済み（scipy resample_poly のフィルタ設計を実装し、Python オラクルと照合）。f32／f64 の積算順差により int16 化後に最大1 LSB のずれが少数サンプル（実測最大4/1600）に出うる | 修正可能 |
| vc/karaoke（logic） | 歌詞整形 clean_text は Python の `\w`（Unicode 単語文字）で判定する | バッチ BR で修正済み（Python `\w` の Unicode 15.0 セマンティクスに完全一致する範囲表を実装し、全コードポイント照合で不一致0件。あわせて原本に無い小文字化を撤去）。本番 Python の Unicode が 15.1 以降だと新規割当文字で差が出うる | 修正可能 |
| vc/trigger | 登録音声は EnCodec（6kbps）で圧縮保存され、登録済みの `.ecdc` ファイルがそのまま再生される | WAV のまま保存する形式に変わり、Python 版で登録した既存の `.ecdc` ファイルは Rust 版では再生できない。復号には EnCodec のニューラルモデルと推論ランタイムが要り、現行スタックには無いため再現不可 | 方式限界 |
| vc/trigger | トリガー音声は共有ミキサーへ "trigger" ソースとして重ねて再生され、音楽再生中でも同時に鳴る | Songbird の通常トラックとして再生するため、音楽再生中はキューの都合で重ならない場合がある。Songbird は通話ごとに1トラック再生が前提で、音楽トラックと独立した重ね再生の口が無い | 方式限界 |
| vc（パネル全般） | パネルは Components V2 で表示する | 主要パネルはバッチ BO で、/vc パネルはバッチ BR で Components V2 化済み。radio パネル等の一部は Embed＋ボタン／セレクトのまま | 修正可能 |

## general 系

| 機能 | 原本の挙動 | Rust版の現状 | 分類 |
|---|---|---|---|
| general/ai | 数式を含む回答は matplotlib の PNG 画像を添付して表示する | 数式画像が無く、文中数式は Unicode 変換・独立数式は latex コードブロックで表示する（画像添付なし） | 修正可能 |
| general/ai | PDF / DOCX 添付は pypdf / python-docx でテキスト抽出して AI に渡す | 抽出が未移植で、常に原本の「読み取れませんでした」エラー文言を返す | 修正可能 |
| general/ai | リンク本文は charset 推定を行って読み取る | charset は UTF-8 前提で読むため、Shift_JIS 等のページは文字化けして AI に渡る | 修正可能 |
| general/bg_cutout | 結果レコードは bot_kv（遠隔バックエンド含む）経由で Web から Bot へ渡り、30秒ポーリングで発行元チャンネルへ投稿される | KvStore に遠隔バックエンドが注入されておらず、現状はローカルファイル（bot_kv.json）が受け渡し媒体。Web が自前 API 経由で書く運用では結果が届かない可能性がある | 要実機 |
| general/commentgacha | 抽選窓はピボットの直後50件（古い側から） | serenity の GetMessages に oldest_first が無いため、窓が「ピボットより後の新しい側50件」になり、候補集合が原本と異なる | 修正可能 |
| general/commentgacha | BOT fixer のコマンド制限（モード判定＋レート制限＋管理者バイパス）が効く | モード判定だけ配線され、レート制限と管理者バイパスは未配線 | 修正可能 |
| general/commentgacha | 再投稿時のアバターは投稿者の表示アバター（ギルドアバター優先） | author.face()（ユーザーアバター→既定）を使い、ギルドアバターが反映されない | 修正可能 |
| general/commentgacha | チャンネル指定は #名前 でも解決できる | ギルドのキャッシュが無い場合はメンション指定のみ解決でき、#名前 指定は Unresolved 扱いになる | 修正可能 |
| general/exp | レベルアップ通知はレベルアップカード画像付き | 画像は未移植で、テキストのみの通知 | 修正可能 |
| general/exp | ステータス確認はステータスカード画像で表示する | カード画像は未移植で、テキスト Embed で代替 | 修正可能 |
| general/exp | EXP ランキングはランキングボード画像（白基調リーダーボード）で表示する | ボード画像は未移植で、テキスト一覧で代替 | 修正可能 |
| general/exp | サーバー活動ボード（activity_board）が /general パネルから開ける | 未移植で、パネルから選んでも「この機能は現在利用できません。」を返す | 修正可能 |
| general/fast_html | 結果 View は TTL 3600秒で自動無効化され、リンクが失効する | 自動無効化を持たず、無効化はボタンのみ（リンクは再起動まで有効なまま） | 修正可能 |
| general/garden | 庭は render_garden_png の画像で表示する | 庭画像は未移植で、Embed のテキスト行（鉢ごとの状態行）で代替 | 修正可能 |
| general/gauge | ゲージ盤面は PNG 画像（render_gauge）で表示する | 盤面 PNG は未移植で、テキスト（軸名・目盛り数値）のみで代替 | 修正可能 |
| general/gauge | 勝者は party_ranking に記録される | party_ranking 記録は保存層の配線待ちで未記録 | 修正可能 |
| general/imakita | BOT fixer のコマンド制限（モード判定＋レート制限＋管理者バイパス）が効く | モード判定だけ配線され、レート制限と管理者バイパスは未配線 | 修正可能 |
| general/items | パネルは items_panel_png の画像付きで表示する | パネル画像は未移植で、テキスト Embed で代替 | 修正可能 |
| general/lottery | パネルは PNG 画像で表示し、前回結果の当選者はユーザー名テキストで表示する | パネル画像は未移植でテキスト Embed で代替。当選者名は名前キャッシュが無いためメンションで代替 | 修正可能 |
| general/market | パネルには matplotlib のチャート画像（market_chart.png）が付く | チャート画像は未移植で、パネルはテキスト表示のみ | 修正可能 |
| general/meme | テキスト折り返しは _miq_wrap の行頭禁則・英単語優先で行う | 折り返しは文字単位の貪欲法のみで、行頭禁則・英単語優先は未再現（改行位置が変わる） | 修正可能 |
| general/meme | ベース画像は PIL の convert("RGB") で RGB 化してから描く | 透過画像は RGBA のまま描くため、透過ベース画像の合成結果が原本と異なる | 修正可能 |
| general/meme | フォントが見つからない場合は PIL の load_default フォールバックで生成を続ける | フォントが1つも見つからない場合は生成エラーになる | 要素材 |
| general/miq | カラー絵文字は Noto Color Emoji のビットマップフォントで描画される | ab_glyph では描けないため、描けない単位は落とす（カラー絵文字が画像から消える） | 要素材 |
| general/miq | 引用文中のロール/チャンネルメンションは実名に置換される（clean_content） | キャッシュで解決できない場合は `@deleted-role` / `#deleted-channel` に倒れる | 修正可能 |
| general/miq | レアリティ・配色・散布系（星空/ハート等）の抽選は Python random の列で決まる | 乱数列が Python と一致しない（重み・分布・範囲は同一、MD5 由来の決定的値は一致） | 方式限界 |
| general/miq | note フォーマットの写真は expand 付きで傾けて配置される | 回転は imageproc で近似し、expand 分のキャンバス拡張を行わない | 修正可能 |
| general/miq | 設定パネルは Components V2 で表示する | 通常の Embed＋コンポーネントで代替 | 方式限界 |
| general/money_panel | ステータスはステータスカード画像（status_panel_png）付きで表示する | 画像は未移植で、テキスト Embed で代替 | 修正可能 |
| general/money_panel | ロールショップ／プレイヤー状況／ギャンブル系（スロット・ダブルアップ・ブラックジャック・BJ対決・ダイス）のボタンが各機能を開く | これらのボタンは未配線で「この機能は現在利用できません。」を返す（ギャンブル系は /game ハブ側でのみ利用可能） | 修正可能 |
| general/panel | /general パネルからギャンブル系アクションも起動できる | ギャンブル系は dispatch 据え置きで「この機能は現在利用できません。」を返す（/game で利用可能） | 修正可能 |
| general/panel | パネルは Components V2 で表示する | Embed＋セレクト（ジャンル／アクション25件ページング）で代替 | 方式限界 |
| general/omikuji | 結果は札画像（PNG、ゲーミングフォーマットはアニメーション GIF）で表示する | 結果画像（render.py）は未移植で、Embed テキストで代替 | 修正可能 |
| general/omikuji | メッセージ発動は日本語設定（guild_locale = ja）のサーバーでのみ起こる | 言語設定ストア未配線のため locale を常に "ja" として扱い、日本語設定でないサーバーでも発動し得る | 修正可能 |
| general/omikuji | BOT fixer のコマンド制限（command_control.guard_message）が効く | command_control の配線待ちで、制限中でも発動し得る | 修正可能 |
| general/pay | 送金完了通知は coin_embed の画像付きで表示する | 完了通知の画像は未移植で、テキストで代替 | 修正可能 |
| general/quick | 選んだアクションは root ごとの既存 dispatch へ委譲されてそのまま実行される | 実行委譲が未接続（スタブ）で、全アクションが「実行委譲は未接続です」と返す | 修正可能 |
| general/quick | レジストリには general / vc / game / support / help の全 root のアクションが含まれ、候補に出る | レジストリは general / vc / help のみで、game / support は供給元未接続のため候補に出ない | 修正可能 |
| general/role_shop | カタログは role_shop_panel_png の画像で表示する | カタログ画像は未移植で、テキスト Embed で代替 | 修正可能 |
| general/role_shop | 10分ごとの定期スイープ（sweep_loop）で期限切れロールが自動で外れる | スイープのタスク登録が未配線で、期限処理は起動時・パネル表示時にしか走らない（期限切れロールが残り続ける） | 修正可能 |
| general/seizon | ランキング盤面・時間帯分析グラフは PNG で表示する | PNG は未移植で、テキストで代替 | 修正可能 |
| general/seizon | on_presence_update でオンライン状態の変化も活動として記録し、高度・分析に反映する | PRESENCE 検知はイベント接続が未接続で、記録されるのはメッセージと VC のみ | 修正可能 |
| general/server_ranking | 盤面は PNG（board.py）で、サーバーアイコン付きで表示する | 盤面 PNG は未移植でテキスト Embed で代替し、サーバーアイコン取得も行わない | 修正可能 |
| general/server_ranking | サーバー分析の収集（メッセージ/VC の記録）が常時走り、ランキングにデータが貯まる | 収集側が Rust 配線に未接続のため、server_analytics.json が無い環境ではランキングは空になる | 修正可能 |
| general/shortcuts | 登録したトリガーメッセージを送るとショートカットが実行される | 実行委譲先（dispatch 群）が未接続のため、一致しても実行されず何も起きない | 修正可能 |
| general/story54 | 54字ぴったりなら原稿用紙風 PNG を公開投稿する | PNG 描画は未移植で、縦書きのテキストグリッドで代替投稿する | 修正可能 |
| general/translation | 再投稿時のアバターは display_avatar（ギルドアバター優先） | Message.member がアバターハッシュを持たないため author.face()（ユーザーアバター→既定）を使う | 修正可能 |
| general/translation | 設定パネルは /general 本体の V2 パネルで表示する | ephemeral の Embed＋セレクト/ボタンで代替 | 方式限界 |
| general/weather | 予報はカード PNG 画像（render_forecast_png、定時投稿の全国天気は render_national_png）で出す | カード画像は未移植で、テキスト Embed で代替 | 修正可能 |
| general/workshop | パネルは workshop_panel_png / craft_panel_png の画像付きで表示する | パネル画像は未移植で、テキスト Embed で代替 | 修正可能 |
| general/workshop | 合成するとクランへ貢献ポイント（clan.award_points）が入る | クラン貢献は未配線で、合成してもクランポイントが入らない | 修正可能 |
| general/judgement | 分類はローカルライブラリ Needle（重み needle3.cact をローカル実行）で行う | Needle を Rust から呼べないため、HTTP 経由の LLM 分類に置換済み（スキーマは原本どおりプロンプト化）。分類結果が原本と一致する保証はない | 方式限界 |
| general/ai_ui | AI 既定モデル／思考強度のパネルは Components V2 で表示する | Embed＋セレクト/ボタンで代替 | 方式限界 |
| general/optout | オプトアウト設定パネルは Components V2 で表示する | Embed＋ボタンで代替 | 方式限界 |
| help | パネルは Components V2 で表示する | Embed＋ボタン/セレクトで代替 | 方式限界 |
| help | View はタイムアウト（600秒）でメッセージが削除される | タイムアウト削除は無く、状態はメモリ上に残り続ける（古いパネルが操作可能なまま残る） | 修正可能 |
| help | プレフィックスコマンドの usage は signature から型情報付きで組み立てる | poise が signature を持たないため引数列から組み立て、オプションの型名は取得できず "string" 固定になる | 方式限界 |
| shared/image | テキスト計測・描画位置は PIL（FreeType）の textbbox 基準 | ab_glyph の advance＋kerning で計測するためピクセル単位で一致せず、描画位置が最大で数ピクセルずれる（全画像系に影響） | 方式限界 |

## support 系

| 機能 | 原本の挙動 | Rust版の現状 | 分類 |
|---|---|---|---|
| support/automod | 投稿者のギルド権限で免除判定し、権限保持者は削除・タイムアウト対象にならない | メンバー情報から権限が引けない場合は免除しない側に倒れ、権限保持者でも違反処理され得る | 修正可能 |
| support/autorole | 参加イベントでメンバー経由で常にロール表・Bot最上位ロールが引け、自動ロールを付与する | ギルドが serenity キャッシュに無い場合は何もせず、自動ロールが付かない | 修正可能 |
| support/errorhandler | コマンド／Cog 個別のエラーハンドラーがあればそちらが優先される | poise に相当機構が無く未実装で、全コマンド共通処理の文面になる | 方式限界 |
| support/errorhandler | 引数不足エラーでは不足した引数の名前を示す | poise のエラーが引数名を持たないため、コマンドの最初の必須引数名で代用し、複数引数では誤った名前が出ることがある | 方式限界 |
| support/guard（command_control） | AGOコマンド制限（BOT fixer ①）は各ルートの dispatch 入口すべてで執行される | /support パネルの dispatch のみに組み込み済みで、general／game 等の他ルート入口では制限が執行されない | 修正可能 |
| support/luna_ai | 生成はストリーミング送信され、返信が逐次表示される | 非ストリーミングで、全文生成後にまとめて送信される | 修正可能 |
| support/luna_ai | リンク本文は ai_context の抽出（タイトル・本文テキスト）で文脈に入る | 簡易実装（タイトル＋タグ除去）で抽出が粗く、返信内容が変わり得る | 修正可能 |
| support/luna_ai | PDF／DOCX 添付はテキスト抽出できればその内容を文脈に使う（抽出失敗時のみ本文のみで続行） | PDF／DOCX 抽出が未移植で、読み取れる添付でも内容が常に無視され本文のみで続行する | 修正可能 |
| support/luna_ai | 同梱アイコンアセットを Webhook アバターに使う | アイコンアセットが未配置で、カスタムアイコン URL が引けた場合だけアバターが付く | 要素材 |
| support/luna_ai | RAG コーパスにはアクションレジストリ由来チャンクも含まれる | ゲームガイド＋コマンド体系の静的チャンクのみで、レジストリ由来の知識で答えられない | 修正可能 |
| support/panel | 利用履歴（action_usage）があるとき「よく使う／最近」履歴セレクトが出る | action_usage が未配線のため、履歴があってもセレクトを出さない | 修正可能 |
| support/panel | ジャンルワープとショートカット登録ボタンがパネルに出る | 他ルートパネル・general 側ショートカットの配線待ちでボタンを出さない | 修正可能 |
| support/panel | 再起動後は panel_recovery がパネルを復旧し、元の所有者のまま操作できる | 復旧は未配線で、状態が無いメッセージは最初に操作した人を所有者として扱う | 修正可能 |
| support/panel | パネルは Components V2（panel_v2 の見た目）で表示される | Components V2 ではなく Embed＋ボタン／セレクトで送られ、見た目が再現されない | 方式限界 |
| support/ops（terminal） | 擬似ターミナルは PTY 接続で、対話プロンプトのエコー等 PTY 前提の表示が出る | パイプ接続で代替し、PTY 前提の表示は再現しない（逐次表示・スレッド内入力・cancel は同じ） | 修正可能 |
| support/ops（all_stats） | !all_stats のシステム値は psutil で取得し、プロジェクト構成は .py ファイルで数える | /proc と std で集め（取れない項目は 0／不明）、プロジェクト構成は .rs ファイルで数えるため表示値が異なる | 修正可能 |
| support/panels2（server_analytics／person_analysis） | 分析結果はヒートマップ・グラフ画像で表示される | 画像はテキスト表で代替される | 修正可能 |
| support/panels2（earthquake） | 地震通知には地図画像が付く | 地図画像は付けず Embed のみ | 修正可能 |
| support/panels2（quest／sns） | 通知メッセージは Components V2 で送られる | Embed＋リンクボタンで送られる | 方式限界 |
| support/server_setup（welcome パネル） | 参加時パネルの game／music／help／money ボタンで該当パネルをその場で開く | パネルは開かず「パネルを再表示できませんでした。…コマンドを実行してください」の案内文を返す | 修正可能 |
| support/panel_recovery | general／vc／help の常駐パネルも再起動後に復旧・再表示される | Rust 側に該当常駐パネルが無いものとして、常にフォールバック文を返す | 修正可能 |
| support/starboard | 転載 Embed の著者アイコンは display_avatar（ギルドアバター優先） | メッセージ著者のアバター（ユーザーアバター）を使うため、ギルドアバター設定時にアイコンが異なる | 修正可能 |
| support/starboard | 自分票の除外のためリアクションしたユーザーを全件列挙して数える | 列挙は1ページ100件・最大1000件までで、1000件超のリアクションでは数がずれて転載判定が変わり得る | 修正可能 |
| support/stickyroles | 退出イベントで常にメンバーを受け取り、退出時のロールを保存して再参加時に復元する | 退出時にメンバー情報が引けない場合はロールが分からず保存しないため、その人は復元されない | 修正可能 |
| support/tempvoice | 一時VCの作成処理はメンバーが引ける前提で進む | メンバーがキャッシュにも API にも無い場合は作成処理を行わない | 修正可能 |
| support/welcome | ウェルカムカードには参加者のアバター実画像が合成される | アバターのダウンロードが未実装で、常にアバター無し時フォールバック（プレースホルダの円＋シルエット）で描かれる | 修正可能 |
| support/welcome | フォント素材が配置されていればウェルカムカード画像が添付される | フォント候補（assets/fonts 配下等）が見つからなければカードなしで Embed のみ送る | 要素材 |
| support/daily_report | 日報 DM には items／workshop 由来の行も含まれる | collect_status が Data 全体を要求するため、ウォレット・市場分のみで items／workshop 由来の行は省略される | 修正可能 |
| support/public_ranking | Web /ranking には bump／up／rta とサーバーボードの行も DB から出る | データ源がローカルの EXP／ウォレットのみで、bump／up／rta とサーバーボードは空で出る | 修正可能 |
| support/quest | フィードが非JSON（RSS 2.0）の場合は RSS フォールバックで解釈して通知する | RSS フォールバックが未移植で、非JSON入力は QuestError になり通知されない | 修正可能 |
| support/sns | 巡回送信が失敗した分は未読のまま残り、次回巡回で再送される | plan_poll が送信全成功前提で seen の最終形を返すため、送信失敗した新着も既読になり通知が失われる | 修正可能 |
| support/mod（guild_settings） | 設定は自前API経由の guild_settings が正で、Web ダッシュボード等で保存した設定が Bot に効く | 遠隔バックエンドが shared KV の実装待ちで、現在はローカルファイル（bot_kv.json）のみが読み書き先になる | 修正可能 |
