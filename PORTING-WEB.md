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
- 未移植: 各ゲーム本体（worldbox/balku/online/lll/dreaming 等の Client / Scene3D）、残り13ページ側の対話処理。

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
  - 残りのクライアント部品（初期描画はサーバー描画で再現済み、対話部分が未移植）: BgCutClient（画像/GIF の背景透過・圧縮と Discord 投稿）、CoderClient（送信・回答表示）、AdsClient（対象サーバー取得・申請送信・取消）、AdminAdsClient（申請一覧取得・承認/却下/停止）、OpMenu（開閉・アカウント表示・自前 API キー管理）、OnePrompterClient（質問フロー全体）、ViewslopperClient（診断実行・結果表示）、viewslopper/history（localStorage 履歴）、ゲーム本体（worldbox の Client/Scene3D。balku/online/lll/dreaming はバッチCEで実装済み・上記参照）
