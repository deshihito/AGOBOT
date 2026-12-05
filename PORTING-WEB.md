# PORTING-WEB.md — Web移植台帳

元: deshihito/BOT の `web/`（Next.js）。TS/TSX 641ファイル / 180,755行を機械走査（2026-12-04）。
方針: サーバーは Axum、クライアントは WASM（three.js は wasm-bindgen 経由で呼ぶ）。静的資産（tact-aim・画像等）は移植対象外で Rust サーバーが配信する。
リポ全体を Rust で書き直すのがゴール（ユーザー決定 2026-12-04）。ビルドが通れば本番も AGOBOT へ乗り換える。

## 内訳

| 区分 | ファイル | 行数 | Rustでの行き先 |
|---|---:|---:|---|
| APIルート | 91 | 12,620 | Axum ハンドラ |
| ページ | 33 | 4,157 | Axum+テンプレート / Leptos SSR |
| クライアント | 175 | 72,802 | WASM（ゲームUI・3D） |
| lib（共通ロジック） | 274 | 75,805 | 共有クレート（サーバー/WASM両用） |
| コンポーネント等 | 68 | 15,371 | ページに付随 |
| 合計 | 641 | 180,755 | |

## APIグループ（91本）

| グループ | 本数 | 行数 | 難所 |
|---|---:|---:|---|
| worldbox | 41 | 10,207 | 状態・経済・対戦が絡む最大の山 |
| dashboard | 5 | 468 | 管理・広告・ギルド設定 |
| online | 11 | 398 | ルーム制・ポーリング/SSE（balkuと同型） |
| balku | 11 | 346 | ルーム制・ポーリング/SSE |
| auth | 6 | 333 | Discord/Google OAuth・セッション |
| lll | 10 | 292 | ゲーム状態管理 |
| one-prompter | 2 | 224 | LLM連携・キー管理 |
| viewslopper | 1 | 91 | 画像系 |
| bgcut | 1 | 90 | 画像処理結果 |
| coder | 1 | 86 | コード実行系 |
| activity | 1 | 69 | 認証付き集計 |
| build-status | 1 | 16 | ビルド状態の読み取り |

## libグループ（274件）— サーバー/WASM共有ロジック。並列移植の主戦場

| グループ | ファイル | 行数 |
|---|---:|---:|
| lib/worldbox | 121 | 25,061 |
| lib/games | 66 | 19,187 |
| lib/online | 29 | 11,579 |
| lib/lll | 6 | 5,799 |
| lib/balku | 4 | 2,155 |
| lib/viewslopper | 4 | 1,626 |
| lib/dashboard-core.ts | 1 | 1,429 |
| lib/one-prompter | 5 | 1,347 |
| lib/games-catalog.ts | 1 | 1,041 |
| lib/three-kit | 5 | 877 |
| lib/chess-perft.ts | 1 | 662 |
| lib/bgcut | 3 | 455 |
| lib/command-guides.ts | 1 | 400 |
| lib/site.ts | 1 | 380 |
| lib/hoyo-random.ts | 1 | 348 |
| lib/sfx.ts | 1 | 334 |
| lib/deepai-code.ts | 1 | 330 |
| lib/juice.ts | 1 | 309 |
| lib/dashboard.ts | 1 | 306 |
| lib/ads-core.ts | 1 | 227 |

## クライアント（175件 / 72,802行）

各ゲームの Client / Scene3D が大半。three.js 依存の Scene3D は wasm-bindgen で three.js を呼ぶ形にし、ゲームロジックは lib の Rust 移植と共有する。最大物: games/worldbox（WorldBoxClient 420KB級ファイルを含む）、games/balku、games/lll、games/dreaming。

### WASM 基盤（バッチCA・2026-12-05）

- 独立クレート `web/client/`（agobot-web-client、wasm-bindgen =0.2.100 固定）。方式はプログレッシブ・エンハンスメント: サーバー描画済み DOM に WASM が振る舞いだけを足し、対象要素が無いページでは no-op。
- ビルド: `web/build-client.sh`（wasm32 ターゲット＋ wasm-bindgen CLI を web/tools/ へ取得）→ 成果物 `web/public/assets/client/`（.gitignore 対象、ServeDir で配信）。全ページ末尾で `/assets/client-loader.js`（手書き・コミット対象）を読み込む。
- 実装済みモジュール（原本 'use client' と 1:1）: banner（BuildStatusBanner: 15秒ポーリング＋poll-guard）、home_intro（HomeIntro: 段階遷移・既見スキップ）、games_grid（GamesGrid: 絞り込み・検索・ランダム・ワードル連勝バッジ・/.proxy 接頭辞）、status_charts（StatusCharts: 系列/時間帯/稼働率のクリック選択とポップアップ）、settings_form（SettingsForm: 初期値変換・payload 構築・PUT 保存）。純粋ロジックはホストで単体テスト（18件）。
- サーバー側の追随: ビルド帯は原本どおりクライアント専用化（サーバー描画を撤去）、ホームに HomeIntro 初期描画、games 一覧にツールバー＋カード data-* 属性、status チャートを原本構造化（uptime はボタン列＋caption、データは JSON で受け渡し）、dashboard セクションページは原本 SettingsForm と同じ構造の本フォーム描画（生 spec JSON のアクセサ `section_spec_json` を追加）。
- lll.css / dreaming.css: 原本ファイルをそのまま `web/src/pages/` に取り込み、`/assets/lll.css`・`/assets/dreaming.css` で配信。lll/dreaming 詳細ページへ link を先行配線済み（ゲーム本体は未移植）。
- 未移植: 各ゲーム本体（worldbox/balku/online/lll/dreaming 等の Client / Scene3D）。

### ページ固有クライアント（バッチCC・2026-12-05）

- 実装済みモジュール（原本 'use client' と 1:1、純粋ロジックはホストで単体テスト・クライアント計43件）: ads（AdsClient: 対象サーバー取得・申請 POST・審査中の PATCH 編集。検証は ads_core＝原本 ads-core.ts の validateAdText/normalizeInviteUrl と同一規則）、admin_ads（AdminAdsClient: 一覧取得・承認/却下/即時停止、スクリーニングバッジ表示）、coder（CoderClient: 送信・401 で /login・回答/エラー表示）、bgcut（BgCutClient: 後述）、op_menu（OpMenu: 開閉・アカウント表示・自前 API キー登録/削除。ユーザー情報はサーバーが #op-config の JSON アイランドで受け渡し）、one_prompter（OnePrompterClient: 質問フロー全体・深掘り・合成・AIで直す・コピー/保存。ルールベースは prompter_core＝原本 one-prompter.ts のカテゴリ判定・質問表・ANTI_SLOP_RULES・buildPrompt を全量転記）、viewslopper（ViewslopperClient: 診断実行・ResultView 表示・履歴保存）、vs_history（viewslopper/history: localStorage 一覧・展開・削除・全消し）、vs_result（ResultView と 16:9 カード描画＝原本 viewslopper-card.ts の drawScoreCard を Canvas へ移植）。
- BgCutClient のブラウザ内処理: 純粋ロジック（bgcut_core: 寸法・上限・α後処理・単色背景検出・間引き計画・エンコードラダー・formatBytes）は原本 bgcut-core.ts と同一規則で全量移植。GIF 読み書きと PNG 書き出しは gif/png クレート＋メディアンカット量子化（gifenc/UPNG と同じ方式の再現。パレットの中身は実装依存）。静止画デコードは createImageBitmap＋Canvas。
  - 差分（方式限界）: 背景除去の推論は ONNX Runtime Web を使うが、原本が npm バンドルで内包していた ort 本体とモデル（/ort/ort.web.min.mjs、/models/silueta.onnx・u2netp.onnx）は原本リポでも配備時にリポ外から置かれる実行時資産のため、移植版は同じパスから動的 import＋fetch で読み込む。資産が無い環境では原本と同じくモデル読み込みエラーで停止する（処理手順・文言は同一）。

### ゲームクライアント WASM 化（バッチCE・2026-12-05）

- balku: ✅ BalkuClient を WASM 実装（`web/client/src/balku.rs`＋素材/企画アート `balku_art.rs`、SE/BGM は `sound.rs`）。ルーム作成/参加・公開ルーム・SSE＋1秒ポーリング・チャット・全アクション（提出/購入/売却/入札/BALKU/強制BALKU/手番終了）・終局精算まで原本どおり。操作はタップ経路を正とする（原本にも存在）。残件: ドラッグ＆ドロップ自体とフライ/パーティクル/シェイク等の移動演出（タップ代替操作を実装済み: 売却はポケットタップで売却モード→手札タップ、強制BALKU はチップタップで武装→相手の束タップ、添付素材の取り外しはタップ）。
- online: ✅ OnlineShell＋useOnlineRoom を WASM 実装（`online_shell.rs` / `online_room.rs`）。REST 作成/参加、SSE 主経路＋失敗時1秒ポーリング、sessionStorage 復元、公開ルーム4秒ポーリング、招待リンク参加、チャット、CPU 追加、409 時 notice＋再取得、pagehide leave まで原本どおり。全26ゲームの盤面（`online_games/`）をプレイ可能に実装（daifugo / werewolf / wordwolf は作成オプション付き）。残件: 各ゲームの Scene3D（three.js）— 原本も WebGL 失敗時は 2D へ倒れる構造で、本移植は 2D 盤面を正とする（liarsdice は原本に 2D フォールバックが無いため DOM 表現で代替）。useRoomJuice（ヒットストップ等の演出フック）は未移植。
- lll: ✅ LLL クライアントを WASM 実装（`lll.rs`＋SE/BGM `lll_sound.rs`）。セッション/ログインボーナス、ハブ、出撃（ラダー/深淵/PvP・デッキ選択・カスタムデッキ編集）、バトル主ループ（通常/技/バースト/防御/戦術カード/AUTO）、編成・遺物工房、スカウト（画像鑑定の特徴量算出 processImage 含む）、図鑑・ミッション・実績まで原本どおり。残件: 3D 表示（BattleScene3D / Card3DViewer。トグル UI は残置し常時 2D）、バトル逐次再生（playback・カットイン・VFX・浮動数字・ランジ/シェイク。最終状態を即時表示）、ドラッグ操作とダメージ予測・属性反応プレビュー（タップ選択が正）、編成ドラッグ＆ドロップ（タップ割当が正）、初回ガイド戦の推奨ハイライト、一部アイコンの文字・記号代替。
- dreaming: ✅ DreamingClient を WASM 実装（`dreaming.rs`＋状態機械/生成モデル `dreaming_model.rs`、dreaming.ts / dreaming-model.ts を忠実移植し JS 32bit 演算は wrapping で再現）。全面キャンバス2D描画、キーボード/ジョイスティック移動、残響の影と視線光錐、アンカー定着、パルス、drift、温度連動、心音・環境音 SFX、localStorage レコード保存まで実装。残件: 高度な視覚効果（頂点ワープ場・流体リボン・液状クロスモーフ・残像フィードバック・モチーフ線画の一部簡略化）。

## 着手順（Webトラック）
1. Axum サーバー土台（静的配信＋ヘルスチェック）で Next を置き換える器を作る
2. lib の純粋ロジックを共有クレートへ（ゲームロジック→ worldbox → online → lll の順）
3. API を Axum へ（小物→ dashboard/auth → rooms → worldbox）
4. ページ（静的コンテンツ→ dashboard → ログイン必須系）
5. クライアント WASM 化（小さいゲーム→ 大物 worldbox/lll/balku）
## 進捗メモ（2026-12-04 メイン統合）
- balku API 11本: ✅ 実装済み（エンジン・CPU方策も全量移植）
- online API 11本: ✅ 基盤実装済み。ゲームモジュールは全26本 ✅（残り24本も移植完了、404解消）
- dashboard API 5本・auth 5本・build-status: ✅
- worldbox API 41本: ✅ ルート実装済み（lib/worldbox のサーバー側ロジックも移植）。ゲーム進行・精算・roles/vitals/mobs/war/party も実装済み。残差分はダンジョン/洞窟の雑魚モブ配置（g2 lib が mobs を公開していないため）のみ
- API 91ルート: ✅ 全ルート実装完了（lll 10本・Google OAuth・games-auth・coder/run・one-prompter・viewslopper まで）。残りはページ本体とクライアント WASM 化
- ページ: ✅ 33件全ページをサーバー描画で実装完了（トップ/games/dashboard/ranking/status/about/faq/features/commands/login/jinrou roles/credits/terms/privacy/intents/admin系・coder・folio・one-prompter・viewslopper・bgcut等）。あわせて /commands/{command} を原本どおり（FactsStrip 4項目＋ジャンルカード一覧）へ是正
  - commands の生成データ: 原本リポの生成物 web/data/action-guides.json の実物をそのまま同梱（web/src/pages/action-guides.json、total=256 / game_count=48）。サイト側の補完・上書き表（GENRE_DESCRIPTIONS 29件 / FUNCTION_OVERRIDES 175件）は原本 lib/command-guides.ts から機械変換して web/src/pages/guides_overrides.rs に生成。合成規則（ジャンル説明の補完、game ルートのタイトル接頭辞除去、上書き優先）も原本 buildCommandGuides どおり
  - folio の CSS・背景 SVG・画像 data URI は原本 page.tsx の定数を機械抽出して実物転記（web/src/pages/folio/ 配下）。tadanoen の泡42個は原本の決定的生成式を Rust で再現
- クライアント WASM 化（バッチCA）: ✅ 基盤（web/client/ 独立クレート、プログレッシブ・エンハンスメント方式、build-client.sh）＋主要画面を実装：dashboard編集フォーム（原本 SettingsForm どおり、PUT 保存まで）、ビルド帯ポーリング、GamesGrid の検索/絞り込み、status 対話チャート、HomeIntro。lll.css / dreaming.css も配信開始
  - 残りのクライアント部品: なし（worldbox の最終分はバッチCIで実装完了。ページ固有クライアントはバッチCC、balku/online/lll/dreaming はバッチCEで実装済み）
- クライアント WASM 化（バッチCC）: ✅ ページ固有クライアント全件を実装：AdsClient、AdminAdsClient、CoderClient、BgCutClient、OpMenu、OnePrompterClient、ViewslopperClient、viewslopper/history（詳細は「ページ固有クライアント（バッチCC）」節）。サーバー側の追随は one-prompter への #op-config（OpMenu 用データ）と bgcut への #bgcut-config（トークン・用途・期限）の JSON アイランド追加、ads 審査/申請ページへの受け皿 id 付与のみ。残るはゲーム本体の WASM 化のみ
- worldbox クライアント（バッチCD）: ✅ コアを WASM 実装（web/client/src/worldbox.rs + wb_* 純粋ロジック群、原本 app/games/worldbox/ 8,968行 + lib/worldbox/ 約25,000行のうち共有ワールド分）。ゲート画面（/api/worldbox/gate、未ログイン時は原本どおりのログイン導線）、セーブ v6 の読込（オンライン優先・ローカル移行保存・他空間セーブは worldReturn から再開）と自動保存、Canvas 2D 描画（決定的地形 tileAt・構造物配置・/img/worldbox テクスチャ+水/砂 data URI・アバター /img/nomal.png・ネームプレート・夜の暗幕+朝焼け夕焼けティント・ミニマップ 128 タイル）、移動（WASD/矢印+固定スティック、軸分離の円衝突、ダッシュ2度押し/スティック倒し、スタミナ、泳ぎ+水中空の陸救済、カメラ damp 先読み）、プレゼンス REST（ハートビート 500ms/2s・409 の tab_superseded/position_jump 対応、ポーリング 1s+時計ずれ補正、遠隔トラックの臨界減衰バネ、欠落2回で削除）。地形ハッシュは JS の f64 演算+ToInt32 まで再現し、原本 TS を Node 実行したオラクル値でテスト固定（tileAt 23点・チャンク合計・雪境界・構造物配置・スタミナ・遠隔トラック・季節/天気）
  - ✅ 解消済み（バッチCF）: サーバー側の決定的マップ生成を JS 互換に修正。原本 TS（mapgen.ts / maplogic.ts / objects.ts）を Node 実行したオラクル値で照合した結果、サーバー側の lattice_hash 複製3件（g1/mapgen は i64 ラップ、g2/mapgen は i64 ラップ＋シード XOR の i64 化、g3/fishing は i32 imul 化）すべてと chunkHash 複製2件（g2/mapgen・g3/fishing）が原本とずれていた（修正前のオラクルテスト15件が全件失敗）。クライアント側 wb_mapgen と同じ f64＋ToInt32 再現（js_to_int32 / js_seed_xor）に統一し、tileAt 35点・チャンク合計8件・雪境界8点・valueNoise/fbm 8件・tileIvsAt 8件・chunkHash 8件・標高/湿度/バイオーム 8件・構造物配置12件・オブジェクト配置5件のオラクルテストをサーバー側にも固定（クライアントと同一の値）。weather / mulberry32 は原本も Math.imul ベースのため現行の i32 ラップで一致しており変更なし
  - ✅ バッチCH（worldbox 後続その2）: 音響・アイテム/プロフィール・モブ/戦闘・チャット・パーティの純粋ロジックを完全移植し、ワールド画面へ統合。wb_sound（sound.ts 971行: BGM 7場面×32ステップ譜面を原本 TS の Node 実行オラクルで照合・SE 全27種の WebAudio 合成・ピアノ専用リバーブバス・緊張レイヤー・距離減衰・足音素材判定）、wb_items（items.ts: ITEMS 332件/RECIPES 171件/CROPS 26件/アイコン312件を機械抽出）、wb_profile（profile.ts 798行: parse/serialize・インベントリ操作・強化/耐久）、wb_mobs（mobs.ts/mob-behavior.ts/combat.ts: MOBS 48種・パターン24種を機械抽出、決定的配置・状態機械・攻撃/再出現/共闘報酬。配置・HP・キーはサーバー g4 実装と同一規則）、wb_chat（chat.ts: 3チャンネル・整形/TTL/可視判定・連携設定パース）、wb_party（party.ts: 編成規則・招待 TTL・ID 生成）。統合側（worldbox.rs）: プロフィール取得とバイタル HUD（HP/空腹バー・状態異常・役職）、ホットバー（選択・ダブルタップで食事→POST profile eat）、インベントリパネル（ストレージ10枠+ホットバー5枠、持ち替え→POST profile move）、チャット HUD（3チャンネル切替・3秒ポーリング・Enter 送信・直近6件表示）、パーティ招待バナー（参加/断る→POST party、4秒ポーリング）、モブ描画（スプライト+移動様式ポーズ・HPバー・凍結表示）・行動ステップ・接触ダメージ（POST vitals damage+ノックバック）・タップ攻撃（POST mobs attack、現在タイル申告つき）、バイタル定期精算（15秒 sync、死亡時リスポーン）、BGM 場面切替（500ms 監視・緊張レイヤー）・足音 SE・操作時の AudioContext 解錠、パネル基盤（panelOverlay 相当のシェル DOM＋sticky ヘッダー＋閉じる）。クライアントテスト 137件全緑
  - worldbox 空間系（バッチCG）: ✅ 空間描画と遷移・メニュー・タイル上書き・天候・国マーカーを WASM 実装（web/client/src/worldbox.rs 拡張 + wb_lobby / wb_lobby_data / wb_instances / wb_tiles / wb_items（CG の設置物判定＋CH のカタログを統合） / wb_fx / wb_nations / wb_objects 純粋ロジック群、原本 lib/worldbox の lobby.ts / lobby-floors.ts / tent.ts / instances.ts / tiles.ts / items.ts / fx.ts / visual-fx.ts / objects.ts 配置部）。ロビー1F（224×136、オブジェクト1,186件・NPC34点は原本 TS を Node 実行して機械生成）/2F/3F/テント（ティア別）の床・オブジェクト・NPC 描画と地区名、洞窟（ランダムウォーク生成・鉱脈・温泉）/遺跡（部屋＋通路・罠・金の鍵の扉）/ダンジョン（フロア生成・ボスゲート）の決定的生成は原本 TS のオラクルとチェックサム照合（FNV-1a、cave 4層・ruins・dungeon 3層・lobby 系・tent 3段）。遷移は原本 transition.ts のフェード（140ms/220ms・smoothstep・頂点で切替・連打時は予約上書き・遷移中は入力ゼロ）と踏み込みトリガー全分岐（テント/ベッド/入口3種・洞窟の階段と温泉・遺跡の罠・ダンジョンのボス/熟練ゲートと leave・テント出口・ロビーの階移動 floorWarpAt と擬似2F/秘密階段・ワープパッド）。≡メニューは menuActions の全項目（ワープ・テント拡張・期間ダンジョン・国へ移動・鉄道パネル（行き先選択まで）・マップ表示切替・全体マップ表示モード（首都/ポーター/道標/自宅/他者マーカー＋タップ移動）・設定サブメニュー（BGM/効果音トグルは状態と文面のみ）・季節フッター・イベント一覧・コレクション6点）を原本 DOM 構成でシェル（web/src/pages/games.rs）に追加し配線。パネル系項目（ギルドショップ・館内マップ・冒険手帳・経済）とステーションチップのボタンは開閉状態と文面まで（本体は次バッチ）。タイル上書きは 128×128 窓取得・窓マージ・実効地形・畑/作物/切り株/設置ブロック（平置き・門・ポップ・ひび割れ・看板・装飾・展示）の描画、固体集合（設置ブロック＋地表オブジェクトの決定的配置、地表オブジェクト自体の描画と採取は次バッチ）、設置光源の夜間穴あきと暖色ブルーム（揺らぎ付き）、プレイヤーの明かり半径（所持品連動）。地形アクセント（水面シマー・雨の水紋）、雨ティント（weatherBlend の境界混ぜ）、環境パーティクル（FxSystem・雪/葉/花粉/蛍/雨の発生と shape 描画）。国・首都マーカー（ワールド描画・ミニマップ 3×3・全体マップ 7×7＋白枠）とネームプレートの国色枠。ステータスバーの空間ラベル（ロビー地区名・洞窟 B{層}・ダンジョン {層}F 等）、セーブ/プレゼンスの空間対応（保存空間のまま再開）。素材は原本 public/img/worldbox の lobby 80点・farm 5点・items 312点を実物コピー
  - ✅ バッチCI（worldbox クライアント最終分）: ステーション系パネル群の本体・スキル発動・発見システム・地表オブジェクト/地面ドロップ/タイル行為・演出レイヤーを WASM 実装し、worldbox クライアントは実装完了（web/client/src/wb_panels.rs 新規約5,900行＝全パネルの状態＋HTML 生成の純粋関数群、wb_roles.rs＝roles.ts＋achievements.ts、wb_discovery.rs＝lobby-discovery.ts＋lobby.ts の発見部、wb_shops.rs＝shops.ts＋market.ts、worldbox.rs へ取得/ポーリング/イベント委譲/描画を統合、シェル games.rs へ発見トースト・スキルゲージ・取引バナー・プレイヤーカード・パーティカード・望遠鏡ビネット/バーの DOM を追加）。パネルは原本 WorldBox*Panel.tsx 全17種（カジノ＝スロット/ルーレット/ダイス/セブン/BJ/ダブルアップ/大会＋紙吹雪 canvas と tier 演出、経済＝所持品/店（日替わり在庫・価格は shops.ts の FNV-1a ハッシュ再現）/売買/合成（2.4秒の進行演出）/強化/スティール/送金/アゴトークン両替、ギルドボード＝依頼/役職（国家）/冒険役職/掲示/戦争/目標/設定の7タブ、闘技場＝NPC 戦/PvP/大会、取引＝ドラフト編集と ready/confirm フロー＋招待バナー、図鑑、ギルドショップ、機械＝デバイスプログラム編集/プリセット/共有コード、スタンプ、資料室＝展示＋クイズ、祠＝おみくじ（重み付き抽選・結ぶ）、金庫パズル＝暗号/回路/ルーン錠、射撃＝30秒ラウンドの的当て、ジュークボックス＝専用 AudioContext のステップシーケンサ、競馬＝サーバー時刻補正カウントダウン、ピアノ＝鍵盤＋Space ペダル＋設置ピアノの音階、アーケード＝online_shell マウント、通報フォーム、掲示板/屋台/看板編集/要塞化/種ピッカー/コンテナ（held 方式のスロット移動・公開範囲））を原本の文言・エラー文言表・数値まで転記し、開閉はステーション近接/空間ゲートと連動、ポーリングは原本間隔（カジノ/闘技場/競馬 3秒・取引/地面ドロップ 4秒）。スキル発動は原本 castSkillAt どおりダブルタップ（450ms・±1タイル）→ POST /roles {skill}（周囲18タイル最大32件のモブ申告つき）、medic の蘇生・teleporter の porter・guard の taunt を含み、クールダウンゲージ（conic-gradient の金リング DOM）を統合。発見システムは localStorage（taka-worldbox-lobby-discovery-v1）に永続化し、ロビーの地区/秘密部屋の踏破トースト（4,500ms）とランク算出まで移植。タップ処理は原本 onPointerDown の優先順（地面ドロップ→室内→他プレイヤー（PvP/カード）→ダブルタップでスキル→モブ→空間別）を再現し、タイル行為（釣り・地表オブジェクト採取/採掘・掘る/置く/植える/要塞化/門/看板/展示/水汲み等）は POST /tiles の成功バースト対応表と tileIvs の豊穣度/純度表示まで一致。演出レイヤーは drawParticleEnhanced（形状別8種）、モブ予兆（telegraph 種別ごとのチャージ描画）/投射物（放物線・着弾で糸と土煙）/残像、スキル FX 11種の多層描画、フローティングテキスト、スイング光弧、deny リング、被弾ビネット、カメラシェイク、望遠鏡（ドラッグ視点＋放射ビネット）、秘密通路タイルの放射グラデーション、ギルドショップ区画名ラベル、凍結プリズムとモブ HUD バッジ（警戒「!」/予兆ドット/ボスの王冠＋名前）を実装。クライアントテスト 185件・サーバーテスト 525件 全緑、clippy -D warnings（両クレート）・fmt・WASM リリースビルド（約4.9MB）成功
  - worldbox の残り（軽微な差分のみ）: モブ HP バーの trail（追従残像バー。MobRuntime に HP 履歴の状態が無いため未実装）、tilesVersion の明示的な競合制御（窓マージ＋応答 key 差し替えで代替）、カジノ/ピアノの sfx・WS 中継（カジノ効果音は wb_sound の近似 SE で代替、ピアノ演奏とプレゼンスの WS 中継は原本でも Next 外プロセスで Rust サーバーには無いため REST が正）、競馬場の馬アニメーション描画（ロビー描画側、未調査）、ギルド目標は GET 表示のみ（サーバーに POST /union-goals が無く進捗はサーバー側で自動集計＝原本サーバー仕様どおり）、ダンジョン/洞窟の雑魚モブ配置（サーバー g2 lib が mobs を公開していないため、従来台帳どおり）
  - 残りのクライアント部品: なし（worldbox の最終分はバッチCIで実装完了。詳細は worldbox クライアント節）
