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
- ページ: 33件中20件をサーバー描画で実装済み（トップ/games/dashboard/ranking/status/about/faq/features/commands/login/jinrou roles/credits/terms/privacy/intents 等）。残り13件（admin系・coder・folio・one-prompter・viewslopper・bgcut等）とクライアント WASM 化（dashboard編集フォーム・worldbox描画・対話チャート等）が残作業
- ページ残り13件: ✅ サーバー描画で実装完了（33件全ページ）。activity/music（/games へのリダイレクトスタブ）、admin、admin/ads、dashboard/ads、dashboard/admin/ads、coder、bgcut/[token]、commands/[command]/[genre]、folio/deshihito、folio/tadanoen、one-prompter、viewslopper、viewslopper/history。あわせて /commands/{command} を原本どおり（FactsStrip 4項目＋ジャンルカード一覧）へ是正
  - commands の生成データ: 原本リポの生成物 web/data/action-guides.json の実物をそのまま同梱（web/src/pages/action-guides.json、total=256 / game_count=48）。サイト側の補完・上書き表（GENRE_DESCRIPTIONS 29件 / FUNCTION_OVERRIDES 175件）は原本 lib/command-guides.ts から機械変換して web/src/pages/guides_overrides.rs に生成。合成規則（ジャンル説明の補完、game ルートのタイトル接頭辞除去、上書き優先）も原本 buildCommandGuides どおり
  - folio の CSS・背景 SVG・画像 data URI は原本 page.tsx の定数を機械抽出して実物転記（web/src/pages/folio/ 配下）。tadanoen の泡42個は原本の決定的生成式を Rust で再現
  - クライアント部品は初期描画までをサーバー描画で再現し、対話部分は WASM バッチ担当として残す: BgCutClient（画像/GIF の背景透過・圧縮のブラウザ内処理と Discord 投稿）、CoderClient（送信・回答表示。API は実装済み）、AdsClient（対象サーバー取得・申請送信・取消）、AdminAdsClient（申請一覧取得・承認/却下/停止）、OpMenu（開閉・アカウント表示・ログイン導線・自前 API キー管理）、OnePrompterClient（質問フロー・コピー/保存/修正）、ViewslopperClient（診断実行と結果表示）、viewslopper/history（localStorage 履歴の一覧・展開・削除）
