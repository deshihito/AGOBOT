//! しりとり（2〜6人）のルールモジュール。
//! 内蔵のカタカナ単語バンクにある単語だけが有効。ひらがな入力はカタカナに正規化する。
//! 次の単語は前の単語の「最後の文字」で始まること（末尾の「ー」は取り除き、
//! 小さい文字は大きい文字として扱う）。同じ単語は2回使えない。
//! 「ン」で終わる単語を出すとその場で脱落（接続先は前の単語のまま）。
//! 1ターンの制限時間は30秒。時間切れも脱落。退出も脱落扱い。最後の1人が勝ち。
//!
//! 原本: deshihito/BOT web/lib/online/games/shiritori.ts
//! 状態: { players, turn, turnEndsAt, requiredStart, history, used,
//!         eliminated, leftSeats, finished, winner, lastEvent }

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct Shiritori;
pub static SHIRITORI: Shiritori = Shiritori;

pub const SHIRITORI_TURN_MS: i64 = 30000;

/// カタカナ単語バンク（この中にある単語だけ提出できる）（原本 SHIRITORI_WORDS）。
pub const SHIRITORI_WORDS: &[&str] = &[
    "アイス",
    "アメ",
    "アヒル",
    "アイロン",
    "アリ",
    "アサリ",
    "アシ",
    "アカリ",
    "アンコ",
    "アオ",
    "イカ",
    "イシ",
    "イス",
    "イヌ",
    "イチゴ",
    "イクラ",
    "イチョウ",
    "イエ",
    "イロ",
    "ウシ",
    "ウマ",
    "ウサギ",
    "ウミ",
    "ウタ",
    "ウドン",
    "ウール",
    "ウグイス",
    "ウニ",
    "エキ",
    "エビ",
    "エサ",
    "エダマメ",
    "エンピツ",
    "エイ",
    "エプロン",
    "エアコン",
    "エンジン",
    "オニ",
    "オカシ",
    "オシロ",
    "オヤツ",
    "オルゴール",
    "オニギリ",
    "オモチャ",
    "オフロ",
    "オセロ",
    "オクラ",
    "オト",
    "オカ",
    "カサ",
    "カメ",
    "カエル",
    "カニ",
    "カゴ",
    "カゼ",
    "カタ",
    "カラス",
    "カガミ",
    "カイ",
    "カブトムシ",
    "カボチャ",
    "カレー",
    "カレンダー",
    "カンガルー",
    "カイガラ",
    "カキ",
    "カタツムリ",
    "カマキリ",
    "カブ",
    "カワ",
    "キツネ",
    "キリン",
    "キノコ",
    "キュウリ",
    "キモノ",
    "キシャ",
    "キウイ",
    "キツツキ",
    "キセル",
    "クマ",
    "クジラ",
    "クツ",
    "クモ",
    "クッキー",
    "クルマ",
    "クマノミ",
    "クギ",
    "クサ",
    "クチ",
    "ケーキ",
    "ケシゴム",
    "ケイタイ",
    "ケムシ",
    "ケサ",
    "コマ",
    "コメ",
    "コイ",
    "コウモリ",
    "コオロギ",
    "コタツ",
    "コアラ",
    "コップ",
    "コブタ",
    "コドモ",
    "コーヒー",
    "ガラス",
    "ガク",
    "ガマ",
    "ガモ",
    "ガイコツ",
    "ガッコウ",
    "ガケ",
    "ガス",
    "ガタ",
    "ガソリン",
    "ギター",
    "ギリ",
    "ギュウニュウ",
    "ギン",
    "グミ",
    "グラフ",
    "グチ",
    "グラス",
    "ゲーム",
    "ゲタ",
    "ゲンキ",
    "ゲージ",
    "ゴリラ",
    "ゴマ",
    "ゴミ",
    "ゴルフ",
    "ゴボウ",
    "ゴキブリ",
    "サカナ",
    "サクラ",
    "サボテン",
    "サメ",
    "サイ",
    "サル",
    "サンダル",
    "サイコロ",
    "サケ",
    "サンマ",
    "シカ",
    "シロ",
    "シマウマ",
    "シロクマ",
    "シチュー",
    "シイタケ",
    "シロイルカ",
    "シソ",
    "シジミ",
    "スイカ",
    "スシ",
    "スズメ",
    "スミレ",
    "スベリダイ",
    "スイッチ",
    "スプーン",
    "スミ",
    "スカート",
    "セミ",
    "セロリ",
    "セイウチ",
    "セーター",
    "センロ",
    "セッケン",
    "セロテープ",
    "ソラ",
    "ソバ",
    "ソファ",
    "ソリ",
    "ソーセージ",
    "ソラマメ",
    "ザル",
    "ザッシ",
    "ザクロ",
    "ザブトン",
    "ザリガニ",
    "ジカン",
    "ジシ",
    "ジテンシャ",
    "ジカ",
    "ズボン",
    "ズーム",
    "ズラ",
    "ゼリー",
    "ゼンマイ",
    "ゾウ",
    "ゾウキ",
    "ゾウリ",
    "ゾンビ",
    "タコ",
    "タマゴ",
    "タヌキ",
    "タイ",
    "タケ",
    "タネ",
    "タオル",
    "タイヨウ",
    "タマネギ",
    "タンバリン",
    "タタミ",
    "チズ",
    "チキュウ",
    "チーズ",
    "チクワ",
    "チリ",
    "チンパンジー",
    "チカラ",
    "チドリ",
    "ツキ",
    "ツバメ",
    "ツル",
    "ツナ",
    "ツミキ",
    "ツチ",
    "ツバキ",
    "ツメ",
    "ツユ",
    "ツノ",
    "テガミ",
    "テント",
    "テーブル",
    "テニス",
    "テマリ",
    "テラ",
    "トマト",
    "トラ",
    "トンボ",
    "トラック",
    "トウモロコシ",
    "トケイ",
    "トビラ",
    "トランプ",
    "トシ",
    "トーフ",
    "トリ",
    "ダイコン",
    "ダチョウ",
    "ダル",
    "ダンボール",
    "ダイ",
    "ダケ",
    "デンシャ",
    "デスク",
    "デコ",
    "デマ",
    "デパート",
    "ドラム",
    "ドア",
    "ドングリ",
    "ドミノ",
    "ドク",
    "ドリル",
    "ドーナツ",
    "ドクダミ",
    "ナス",
    "ナシ",
    "ナミ",
    "ナベ",
    "ナツ",
    "ナマコ",
    "ナマエ",
    "ナワ",
    "ニンジン",
    "ニワトリ",
    "ニク",
    "ニシン",
    "ニワ",
    "ヌノ",
    "ヌリ",
    "ヌマ",
    "ヌリエ",
    "ネコ",
    "ネギ",
    "ネズミ",
    "ネクタイ",
    "ネンド",
    "ネツ",
    "ネマキ",
    "ネコジャラシ",
    "ノコギリ",
    "ノリ",
    "ノミ",
    "ノート",
    "ノド",
    "ノラネコ",
    "ハサミ",
    "ハナ",
    "ハシ",
    "ハト",
    "ハナビ",
    "ハムスター",
    "ハチ",
    "ハクチョウ",
    "ハブラシ",
    "ハリネズミ",
    "ハエ",
    "バナナ",
    "バター",
    "バケツ",
    "バイク",
    "バラ",
    "バッグ",
    "バス",
    "ヒツジ",
    "ヒマワリ",
    "ヒヨコ",
    "ヒザ",
    "ヒゲ",
    "ヒカリ",
    "ヒトデ",
    "ヒモ",
    "ヒル",
    "フネ",
    "フクロウ",
    "フラミンゴ",
    "フジ",
    "フデ",
    "フユ",
    "フタ",
    "フライパン",
    "フグ",
    "フトン",
    "ブドウ",
    "ブタ",
    "ブーツ",
    "ブロッコリー",
    "ヘビ",
    "ヘチマ",
    "ヘリコプター",
    "ヘソ",
    "ヘアピン",
    "ヘヤ",
    "ヘルメット",
    "ペンギン",
    "ペン",
    "ペーパー",
    "ペア",
    "ペンネ",
    "ペンキ",
    "ホタル",
    "ホシ",
    "ホウキ",
    "ホッチキス",
    "ホネ",
    "ホウレンソウ",
    "ホテル",
    "ボウシ",
    "ボール",
    "ボタン",
    "ボウリング",
    "ボクジョウ",
    "ボード",
    "ビル",
    "ビワ",
    "ビーチ",
    "ビンゴ",
    "プール",
    "プリン",
    "プチ",
    "パンダ",
    "パイ",
    "パセリ",
    "パズル",
    "ポスト",
    "ポテト",
    "ポケット",
    "マメ",
    "マクラ",
    "マッチ",
    "マゴ",
    "マンボウ",
    "マグロ",
    "マツ",
    "マナティー",
    "マスク",
    "マダイ",
    "ミカン",
    "ミミ",
    "ミソ",
    "ミズ",
    "ミツバチ",
    "ミルク",
    "ミミズ",
    "ミソシル",
    "ミカヅキ",
    "ミチ",
    "ムシ",
    "ムギ",
    "ムネ",
    "ムカデ",
    "ムササビ",
    "ムラ",
    "ムチ",
    "メガネ",
    "メダカ",
    "メモ",
    "メロン",
    "メイシ",
    "メジロ",
    "メダマヤキ",
    "モモ",
    "モグラ",
    "モリ",
    "モチ",
    "モノレール",
    "モクバ",
    "モーター",
    "ヤギ",
    "ヤマ",
    "ヤシ",
    "ヤカン",
    "ヤサイ",
    "ヤドカリ",
    "ヤシガニ",
    "ヤネ",
    "ユキ",
    "ユメ",
    "ユリ",
    "ユビ",
    "ユカタ",
    "ユウレイ",
    "ユキダルマ",
    "ヨット",
    "ヨウカン",
    "ヨモギ",
    "ヨル",
    "ヨウカイ",
    "ヨウナシ",
    "ヨツバ",
    "ライオン",
    "ランプ",
    "ラッパ",
    "ライチョウ",
    "ラッコ",
    "ラクダ",
    "ラジオ",
    "ライチ",
    "ラッキョウ",
    "リボン",
    "リス",
    "リンゴ",
    "リュック",
    "リモコン",
    "ルビー",
    "ルリ",
    "ルール",
    "ルーペ",
    "ルッコラ",
    "レモン",
    "レンガ",
    "レストラン",
    "レタス",
    "レール",
    "レジ",
    "レインコート",
    "ロケット",
    "ロボット",
    "ロープ",
    "ロウソク",
    "ロバ",
    "ワニ",
    "ワタ",
    "ワラ",
    "ワシ",
    "ワカメ",
    "ワイン",
    "ワタアメ",
    "ワラビ",
    "ワンピース",
    "ワスレナグサ",
    "アライグマ",
    "オオカミ",
    "カバ",
    "チーター",
    "ヒョウ",
    "ジャガー",
    "バイソン",
    "アルパカ",
    "カピバラ",
    "ポニー",
    "イワシ",
    "サバ",
    "アジ",
    "カツオ",
    "ブリ",
    "ヒラメ",
    "カレイ",
    "ウナギ",
    "ドジョウ",
    "フナ",
    "キンギョ",
    "ハゼ",
    "ボラ",
    "スズキ",
    "タチウオ",
    "クワガタ",
    "バッタ",
    "スズムシ",
    "テントウムシ",
    "ダンゴムシ",
    "カモメ",
    "トキ",
    "コウノトリ",
    "サギ",
    "エミュー",
    "キジ",
    "ウズラ",
    "モズ",
    "ヒバリ",
    "ムクドリ",
    "オオワシ",
    "タカ",
    "トビ",
    "ウミガメ",
    "ミーアキャット",
    "ヌイグルミ",
    "ラーメン",
    "テンプラ",
    "トンカツ",
    "カツドン",
    "オヤコドン",
    "チャーハン",
    "ギョウザ",
    "シュウマイ",
    "ハンバーグ",
    "ステーキ",
    "オムライス",
    "ナポリタン",
    "グラタン",
    "ドリア",
    "ピザ",
    "パスタ",
    "スパゲッティ",
    "サンドイッチ",
    "ホットドッグ",
    "ハンバーガー",
    "サラダ",
    "スープ",
    "コロッケ",
    "メンチカツ",
    "エビフライ",
    "カラアゲ",
    "ヤキトリ",
    "スキヤキ",
    "シャブシャブ",
    "オデン",
    "タコヤキ",
    "オコノミヤキ",
    "タイヤキ",
    "カステラ",
    "センベイ",
    "ダンゴ",
    "チョコレート",
    "キャンディー",
    "ガム",
    "マシュマロ",
    "ポップコーン",
    "ジャム",
    "ヨーグルト",
    "ウインナー",
    "ハム",
    "ベーコン",
    "ビール",
    "ウイスキー",
    "ショウチュウ",
    "ニホンシュ",
    "ジュース",
    "コーラ",
    "サイダー",
    "ココア",
    "コウチャ",
    "ミートソース",
    "ミートパイ",
    "ミートボール",
    "ミートローフ",
    "マーボードウフ",
    "ヤキイモ",
    "ヤキイモアイス",
    "ナタデココ",
    "ナイフ",
    "ナプキン",
    "ナメコ",
    "ナルト",
    "ナン",
    "ナガイモ",
    "ピーマン",
    "ジャガイモ",
    "サツマイモ",
    "サトイモ",
    "レンコン",
    "コマツナ",
    "チンゲンサイ",
    "ハクサイ",
    "キャベツ",
    "ショウガ",
    "ニンニク",
    "ミョウガ",
    "カリフラワー",
    "アスパラガス",
    "ゴーヤ",
    "アンズ",
    "ウメ",
    "サクランボ",
    "イチジク",
    "パイナップル",
    "マンゴー",
    "パパイヤ",
    "グレープフルーツ",
    "ドラゴンフルーツ",
    "アボカド",
    "オリーブ",
    "ココナッツ",
    "アーモンド",
    "カシューナッツ",
    "ピスタチオ",
    "ヘーゼルナッツ",
    "タケノコ",
    "ツクシ",
    "キンピラ",
    "ベッド",
    "タンス",
    "クローゼット",
    "テレビ",
    "レイゾウコ",
    "センタクキ",
    "ソウジキ",
    "センプウキ",
    "ストーブ",
    "カメラ",
    "ビデオ",
    "ピアノ",
    "バイオリン",
    "フルート",
    "トランペット",
    "リコーダー",
    "ハーモニカ",
    "クレーンシャ",
    "タクシー",
    "ヒコウキ",
    "ボート",
    "カヌー",
    "パトカー",
    "キュウキュウシャ",
    "ショウボウシャ",
    "ブルドーザー",
    "フォークリフト",
    "コウエン",
    "ヒロバ",
    "ミナト",
    "クウコウ",
    "ビョウイン",
    "ユウビンキョク",
    "ケイサツ",
    "トショカン",
    "ハクブツカン",
    "ドウブツエン",
    "カイギ",
    "カイシャ",
    "ショルイ",
    "ハンコ",
    "インカン",
    "クリップ",
    "ファイル",
    "バインダー",
    "ランドセル",
    "ツクエ",
    "コクバン",
    "チョーク",
    "キュウショク",
    "スマホ",
    "タブレット",
    "モニター",
    "キーボード",
    "マウス",
    "スキャナー",
    "ドローン",
    "ヘッドホン",
    "イヤホン",
    "スピーカー",
    "マイク",
    "サッカー",
    "ヤキュウ",
    "バスケ",
    "バレー",
    "マラソン",
    "ボクシング",
    "ジュウドウ",
    "ケンドウ",
    "カラテ",
    "レスリング",
    "スイミング",
    "スケートボード",
    "カルタ",
    "ハナフダ",
    "ショウギ",
    "イゴ",
    "チェス",
    "スゴロク",
    "ダーツ",
    "ビリヤード",
    "ピンポン",
    "バドミントン",
    "フラフープ",
    "ケンダマ",
    "メンコ",
    "オハジキ",
    "ビーダマ",
    "シャボンダマ",
    "フウセン",
    "ヨーヨー",
    "ブランコ",
    "シーソー",
    "テツボウ",
    "トビバコ",
    "ナワトビ",
    "バーベキュー",
    "ハンモック",
    "ランタン",
    "オーブン",
    "トースター",
    "スイハンキ",
    "ミキサー",
    "ホウチョウ",
    "マナイタ",
    "キッチン",
    "コンロ",
    "トイレ",
    "ゲンカン",
    "ベランダ",
    "カイダン",
    "エレベーター",
    "エスカレーター",
    "カーテン",
    "カーペット",
    "フスマ",
    "ショウジ",
    "カベ",
    "モウフ",
    "シーツ",
    "チューリップ",
    "アジサイ",
    "タンポポ",
    "クローバー",
    "コスモス",
    "カーネーション",
    "キク",
    "ハス",
    "ススキ",
    "ポインセチア",
    "アロエ",
    "ツタ",
    "シダ",
    "コケ",
    "オンガク",
    "エイゴ",
    "リカ",
    "サンスウ",
    "コクゴ",
    "タイイク",
    "シュクダイ",
    "ジュギョウ",
    "キョウシツ",
    "センセイ",
    "トモダチ",
    "キョウカショ",
    "クレヨン",
    "エノグ",
    "ハル",
    "アキ",
    "カミナリ",
    "ジシン",
    "カザン",
    "ツナミ",
    "ニジ",
    "サバク",
    "ミズウミ",
    "サンゴ",
    "シオ",
    "タニ",
    "ヨウガタ",
    "ホシゾラ",
    "シャツ",
    "コート",
    "ジャケット",
    "パーカー",
    "スーツ",
    "ドレス",
    "スニーカー",
    "クツシタ",
    "ハンカチ",
    "ファスナー",
    "ネックレス",
    "ユビワ",
    "サングラス",
    "アタマ",
    "カオ",
    "クビ",
    "ウデ",
    "ヒジ",
    "カカト",
    "コシ",
    "シタ",
    "ホホ",
    "マユ",
    "マツゲ",
    "モルモット",
    "オカピ",
    "オオアリクイ",
    "センザンコウ",
    "ウォンバット",
    "コヨーテ",
    "サーバルキャット",
    "タツノオトシゴ",
    "ダイオウイカ",
    "ピラルク",
    "ハリセンボン",
    "ミノカサゴ",
    "ペリカン",
    "カワセミ",
    "ブンチョウ",
    "エトピリカ",
    "ホオジロ",
    "ミヤマクワガタ",
    "コーカサスオオカブト",
    "アゲハチョウ",
    "ショウリョウバッタ",
    "イナゴ",
    "アブラゼミ",
    "ヒグラシ",
    "ゲンジボタル",
    "ギンヤンマ",
    "アキアカネ",
    "カナブン",
    "アリジゴク",
    "タランチュラ",
    "ゲジ",
    "カツカレー",
    "ガパオライス",
    "ラザニア",
    "ラビオリ",
    "クロワッサン",
    "マフィン",
    "バゲット",
    "ミルフィーユ",
    "モンブラン",
    "ババロア",
    "タルト",
    "ガトーショコラ",
    "フィナンシェ",
    "パンケーキ",
    "ビスケット",
    "ウエハース",
    "マゼソバ",
    "テンドン",
    "カイセンドン",
    "ゾウスイ",
    "タマゴヤキ",
    "アツアゲ",
    "カマボコ",
    "ネギマ",
    "レバー",
    "ヒレカツ",
    "エビカツ",
    "スイトン",
    "クラムチャウダー",
    "ガスパチョ",
    "カフェオレ",
    "エスプレッソ",
    "ウーロンチャ",
    "ルイボスティー",
    "ホウジチャ",
    "スムージー",
    "フロート",
    "ラムネ",
    "ランブータン",
    "スターフルーツ",
    "スモモ",
    "プルーン",
    "カボス",
    "イヨカン",
    "ブンタン",
    "モロヘイヤ",
    "クウシンサイ",
    "スナップエンドウ",
    "マイタケ",
    "エリンギ",
    "トリュフ",
    "モズク",
    "ラベンダー",
    "オレガノ",
    "カモミール",
    "キンモクセイ",
    "クチナシ",
    "ユキヤナギ",
    "ナデシコ",
    "フジバカマ",
    "ウド",
    "ショベルカー",
    "ミキサーシャ",
    "オープンカー",
    "ワゴン",
    "ハッチバック",
    "スクーター",
    "ロードバイク",
    "シンカンセン",
    "ゴンドラ",
    "フェリー",
    "モーターボート",
    "ヒコウセン",
    "パラグライダー",
    "ショクブツエン",
    "プラネタリウム",
    "ミンシュク",
    "キャンプジョウ",
    "ゲームセンター",
    "ドーム",
    "コウバン",
    "ギンコウ",
    "ホイクエン",
    "コウコウ",
    "ジュク",
    "カッター",
    "モノサシ",
    "テチョウ",
    "オデコ",
    "リンス",
    "バスタオル",
    "モップ",
    "センザイ",
    "ドライバー",
    "スパナ",
    "ナット",
    "カギ",
    "ホイッスル",
    "テブクロ",
    "ピアス",
    "ベルト",
    "トートバッグ",
    "ボストンバッグ",
    "サイフ",
    "ヤクザイシ",
    "ショウボウシ",
    "ウェイター",
    "ウンテンシ",
    "プログラマー",
    "アナウンサー",
    "ハイユウ",
    "ダンサー",
    "ラクゴカ",
    "ギタリスト",
    "ガカ",
    "ノウカ",
    "ダイク",
    "パティシエ",
    "センシュ",
    "コーチ",
    "スカッシュ",
    "アイスホッケー",
    "カバディ",
    "アーチェリー",
    "ボディビル",
    "リレー",
    "ハバトビ",
    "エンバンナゲ",
    "スキー",
    "スピードスケート",
    "ボブスレー",
    "サーフィン",
    "セーリング",
    "モトクロス",
    "カート",
    "オオアメ",
    "ドウクツ",
    "コオリ",
    "セキドウ",
    "ツンドラ",
    "コウゲン",
    "オンセン",
    "シャカイ",
    "ジャングルジム",
    "ウンテイ",
    "ジグソーパズル",
    "ラジコン",
    "マンゲキョウ",
    "ダルマオトシ",
    "マージャン",
    "セナカ",
    "スネ",
    "テクビ",
    "ジンゾウ",
    "キンニク",
    "キイロ",
    "ピンク",
    "キン",
    "グレー",
    "カーキ",
    "サトウ",
    "ワサビ",
    "ケチャップ",
    "マーガリン",
    "ゴマアブラ",
    "ダシ",
    "コリアンダー",
    "ナツメグ",
    "リンゴジュース",
    "アケビ",
    "アゲハ",
    "アサヒ",
    "アザラシ",
    "アシナガバチ",
    "アナグマ",
    "アナゴ",
    "アユ",
    "アラシ",
    "アリクイ",
    "アルマジロ",
    "アワビ",
    "アンパン",
    "イケ",
    "イタチ",
    "イチバ",
    "インク",
    "インコ",
    "インターホン",
    "ウェイトレス",
    "ウワギ",
    "ウワバキ",
    "ウンテンシュ",
    "エイセイ",
    "エキイン",
    "オウム",
    "オカリナ",
    "オタマ",
    "オチャ",
    "オナカ",
    "オニヤンマ",
    "オーボエ",
    "カイコ",
    "カキゴオリ",
    "カスタネット",
    "カナリア",
    "カフェ",
    "カマ",
    "カメラマン",
    "カンゾウ",
    "カンパチ",
    "キキュウ",
    "キャスター",
    "キュウドウ",
    "キリ",
    "クスリ",
    "クラゲ",
    "クルミ",
    "クレソン",
    "クワ",
    "クワイ",
    "ケトル",
    "ケーブルカー",
    "コウテイ",
    "コゲラ",
    "コゴミ",
    "コテージ",
    "コリドラス",
    "コンイロ",
    "コンビニ",
    "サイクリング",
    "サイバシ",
    "サイレン",
    "サウナ",
    "サザエ",
    "サシミ",
    "サラ",
    "シェフ",
    "シオカラトンボ",
    "シジュウカラ",
    "シマ",
    "シモ",
    "シャチ",
    "シャベル",
    "シャンプー",
    "シャーペン",
    "シュラフ",
    "スイゾクカン",
    "スイトウ",
    "スギ",
    "スズメバチ",
    "スタンプ",
    "スダチ",
    "スノボ",
    "スペースシャトル",
    "スポンジ",
    "スモウ",
    "セイフク",
    "ソウジ",
    "ソウメン",
    "ソツギョウシキ",
    "タイオンケイ",
    "タイフウ",
    "タカナ",
    "タキ",
    "タッキュウ",
    "タラノメ",
    "チェロ",
    "チキン",
    "チャイロ",
    "チャンピオン",
    "チューバ",
    "ツララ",
    "ティンパニ",
    "テンイン",
    "トウニュウ",
    "トカゲ",
    "トノサマバッタ",
    "トロッコ",
    "トロンボーン",
    "ナガグツ",
    "ナツメ",
    "ナマズ",
    "ナメクジ",
    "ニュウガクシキ",
    "ネオンテトラ",
    "ハイ",
    "ハイエナ",
    "ハマグリ",
    "ハマチ",
    "ハミガキ",
    "ハモ",
    "ハルマキ",
    "ハントウ",
    "ハープ",
    "ヒノキ",
    "ヒヤムギ",
    "フェレット",
    "フォーク",
    "フキ",
    "ホケンシツ",
    "ホタテ",
    "ホッケー",
    "ホットケーキ",
    "ホンダナ",
    "マス",
    "マフラー",
    "マラカス",
    "マングース",
    "マンゴスチン",
    "マンドリン",
    "ミズナ",
    "ミツバ",
    "ミドリ",
    "ミンミンゼミ",
    "メジャー",
    "モミジ",
    "ヤキソバ",
    "ヤスデ",
    "ヤスリ",
    "ヤマガラ",
    "ヤマモモ",
    "ヤモリ",
    "ユウエンチ",
    "ユウヒ",
    "ユズ",
    "ユリネ",
    "ヨウム",
    "ライム",
    "ラグビー",
    "リゾット",
    "リュージュ",
    "レンチ",
    "ロウカ",
    "ロッジ",
    "ガイド",
    "ガソリンスタンド",
    "ギンナン",
    "グアバ",
    "グライダー",
    "ジェットスキー",
    "ジャッカル",
    "ジューサー",
    "ジョウギ",
    "ズッキーニ",
    "デグー",
    "デンワ",
    "ドライヤー",
    "バイキン",
    "ビオラ",
    "ビジュツカン",
    "ビデオカメラ",
    "ビーツ",
    "ブラシ",
    "ベタ",
    "ボールペン",
    "パイロット",
    "パプリカ",
    "プレコ",
    "ペンチ",
    "ポット",
    "ポテチ",
    "シマリス",
    "カモシカ",
    "ミンク",
    "ニホンジカ",
    "マンドリル",
    "コアリクイ",
    "ディンゴ",
    "フェネック",
    "マーモット",
    "レッサーパンダ",
    "スカンク",
    "カワウソ",
    "イルカ",
    "ザトウクジラ",
    "オカメインコ",
    "ミミズク",
    "シマフクロウ",
    "ヘラサギ",
    "タンチョウ",
    "クイナ",
    "カクレクマノミ",
    "ハコフグ",
    "アンコウ",
    "イシダイ",
    "クロダイ",
    "メバル",
    "オイカワ",
    "モロコ",
    "ギギ",
    "キアゲハ",
    "モンキチョウ",
    "エンマコオロギ",
    "ケラ",
    "ハンミョウ",
    "オサムシ",
    "オオクワガタ",
    "タマムシ",
    "ゾウムシ",
    "ペペロンチーノ",
    "ボロネーゼ",
    "クアトロフォルマッジ",
    "オムソバ",
    "ヒロシマヤキ",
    "ワッフル",
    "ミルクレープ",
    "マドレーヌ",
    "アフォガート",
    "スフレ",
    "コンポート",
    "シャーベット",
    "ミックスジュース",
    "ラッシー",
    "アクアパッツァ",
    "アヒージョ",
    "キッシュ",
    "ジャンバラヤ",
    "ナチョス",
    "ケサディーヤ",
    "バインミー",
    "カオマンガイ",
    "チャプチェ",
    "スンドゥブ",
    "ラクレット",
    "プレッツェル",
    "ビーフストロガノフ",
    "ペリメニ",
    "ケール",
    "グリーンリーフ",
    "トレビス",
    "フェンネル",
    "セージ",
    "ローリエ",
    "オオバ",
    "ツルムラサキ",
    "フキノトウ",
    "ジネンジョ",
    "ペコロス",
    "フェイジョア",
    "サポジラ",
    "アメリカンチェリー",
    "ブラックベリー",
    "ハスカップ",
    "グーズベリー",
    "サジー",
    "ヒヤシンス",
    "アネモネ",
    "スイートピー",
    "ジギタリス",
    "アナベル",
    "ヤマアジサイ",
    "テッポウユリ",
    "オニユリ",
    "ササユリ",
    "カタクリ",
    "アツモリソウ",
    "ガムテープ",
    "リョウメンテープ",
    "ハンガー",
    "ハタキ",
    "タワシ",
    "ラップ",
    "ステープラー",
    "アナアケパンチ",
    "ゲンコウヨウシ",
    "フウトウ",
    "キッテ",
    "スタジアム",
    "シアター",
    "マンガキッサ",
    "セントウ",
    "ホームセンター",
    "ヤタイ",
    "バー",
    "ロープウェイ",
    "トゥクトゥク",
    "キャンピングカー",
    "デンキジドウシャ",
    "カンゴシ",
    "ベンゴシ",
    "シホウショシ",
    "ジャーナリスト",
    "スタイリスト",
    "ソムリエ",
    "ショコラティエ",
    "アイスダンス",
    "ビッグエア",
    "スロープスタイル",
    "テコンドー",
    "シラット",
    "サンボ",
    "キックボクシング",
    "ゲートボール",
    "ディスクゴルフ",
    "アルティメット",
    "ポートボール",
    "ラクロス",
    "バンディ",
    "ボッチャ",
    "タイイクサイ",
    "ガクエンサイ",
    "リンカンガッコウ",
    "セイジンシキ",
    "リュウヒョウ",
    "ライメイ",
    "ミゾレ",
    "ユウダチ",
    "ユウヤケ",
    "アンドロメダ",
    "ミナミジュウジセイ",
    "スイセイ",
    "クチビル",
    "ミミタブ",
    "ツマサキ",
    "オヤユビ",
    "クスリユビ",
    "ホクロ",
    "ベージュ",
    "インディゴ",
    "コバルト",
    "トパーズ",
    "ヒスイ",
    "ダイヤモンド",
    "ガーネット",
    "ミネストローネ",
    "ポタージュ",
    "ハヤシライス",
    "ガンモドキ",
    "ヒヤシチュウカ",
    "カケソバ",
    "ソテー",
    "コンフィ",
    "リエット",
    "マキアート",
    "コルタード",
    "レモンティー",
    "マサラチャイ",
    "マルガリータ",
    "ピニャコラーダ",
    "ジントニック",
    "ウメシュ",
    "リカオン",
    "ジュゴン",
    "オランウータン",
    "バン",
    "オオバン",
    "ツマグロヒョウモン",
    "タコセン",
    "バウムクーヘン",
    "マカロン",
    "トムヤムクン",
    "サムゲタン",
    "ユッケジャン",
    "シュトーレン",
    "サイシン",
    "リュウガン",
    "ロンガン",
    "シュンラン",
    "サインペン",
    "フェルトペン",
    "フデペン",
    "ハシビロコウ",
    "コンドル",
    "ハゲワシ",
    "ミサゴ",
    "ノスリ",
    "ハヤブサ",
    "イヌワシ",
    "クマタカ",
    "エナガ",
    "ゴジュウカラ",
    "ツグミ",
    "ジョウビタキ",
    "ルリビタキ",
    "オオルリ",
    "ウミネコ",
    "ユリカモメ",
    "コアジサシ",
    "カワガラス",
    "ヤマセミ",
    "ブッポウソウ",
    "サンコウチョウ",
    "キバシリ",
    "ヒヨドリ",
    "クジャク",
    "ハクトウワシ",
    "カケス",
    "オナガ",
    "ワタリガラス",
    "ミヤコドリ",
    "ハマシギ",
    "コチドリ",
    "リスザル",
    "ワオキツネザル",
    "メガネザル",
    "スローロリス",
    "ヒヒ",
    "テナガザル",
    "ボノボ",
    "サイチョウ",
    "オニオオハシ",
    "アマガエル",
    "アカガエル",
    "サンショウウオ",
    "ミズクラゲ",
    "エチゼンクラゲ",
    "カブトガニ",
    "オウムガイ",
    "シャコ",
    "サワガニ",
    "ホタルイカ",
    "ニジマス",
    "ヤマメ",
    "イワナ",
    "アマゴ",
    "サクラマス",
    "ヒメマス",
    "ビワマス",
    "アイナメ",
    "カサゴ",
    "キス",
    "ヘラクレスオオカブト",
    "アトラスオオカブト",
    "ニジイロクワガタ",
    "ヒラタクワガタ",
    "ノコギリクワガタ",
    "シロアリ",
    "モンガラカワハギ",
    "カワハギ",
    "ウマヅラハギ",
    "イトヒキアジ",
    "コバンザメ",
    "シュモクザメ",
    "ジンベエザメ",
    "トラザメ",
    "ネコザメ",
    "ノドグロ",
    "キンメダイ",
    "クエ",
    "マハタ",
    "アカムツ",
    "アカガイ",
    "トリガイ",
    "ミルガイ",
    "タイラギ",
    "カミキリムシ",
    "オトシブミ",
    "ハムシ",
    "ハキリアリ",
    "マルハナバチ",
    "クマバチ",
    "シュークリーム",
    "エクレア",
    "カヌレ",
    "ティラミス",
    "パンナコッタ",
    "ブラウニー",
    "クレープ",
    "チュロス",
    "ザルソバ",
    "トロ",
    "チュウトロ",
    "アカミ",
    "エンガワ",
    "ネギトロ",
    "テッカマキ",
    "カッパマキ",
    "アオリイカ",
    "マダコ",
    "クルマエビ",
    "ズワイガニ",
    "タラバガニ",
    "ケガニ",
    "ワタリガニ",
    "シャケ",
    "スケトウダラ",
    "マダラ",
    "ギンダラ",
    "サワラ",
    "ホッケ",
    "コマイ",
    "シシャモ",
    "ワカサギ",
    "モナカ",
    "ダイフク",
    "オハギ",
    "サクラモチ",
    "カシワモチ",
    "コンペイトウ",
    "ウイロウ",
    "ポンデケージョ",
    "フルーツポンチ",
    "オムレツ",
    "ピラフ",
    "クスクス",
    "パテ",
    "テリーヌ",
    "フェットチーネ",
    "フジッリ",
    "カフェラテ",
    "カプチーノ",
    "モヒート",
    "ダイキリ",
    "クズモチ",
    "ワラビモチ",
    "ミツマメ",
    "アンミツ",
    "トンジル",
    "ケンチンジル",
    "バジル",
    "パクチー",
    "ミント",
    "タイム",
    "ローズマリー",
    "ディル",
    "ラディッシュ",
    "チコリ",
    "アセロラ",
    "カシス",
    "ラズベリー",
    "ブルーベリー",
    "クランベリー",
    "パッションフルーツ",
    "フリージア",
    "ラナンキュラス",
    "ムスカリ",
    "クロッカス",
    "パンジー",
    "ペチュニア",
    "マリーゴールド",
    "ジニア",
    "サルビア",
    "ホウセンカ",
    "オシロイバナ",
    "ケイトウ",
    "ニチニチソウ",
    "ツユクサ",
    "ハナショウブ",
    "アヤメ",
    "カキツバタ",
    "シャクヤク",
    "アカショウビン",
    "スコーン",
    "チャンポン",
    "ツケメン",
    "タンメン",
    "キツネウドン",
    "タヌキウドン",
    "サーモン",
    "ミズヨウカン",
    "トコロテン",
    "カルカン",
    "スイセン",
    "シクラメン",
    "マツバボタン",
    "ヤーコン",
    "ホルン",
    "シロフォン",
    "スケルトン",
    "スラックライン",
    "シアン",
    "ゼミ",
    "ゼニガメ",
    "ゼラニウム",
    "ゼロ",
    "ゼンザイ",
    "ゼツボウ",
    "ゼンコク",
    "ゼンタイ",
    "ゼンゴ",
    "ゼンカ",
];

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn small_to_large(ch: char) -> char {
    match ch {
        'ァ' => 'ア',
        'ィ' => 'イ',
        'ゥ' => 'ウ',
        'ェ' => 'エ',
        'ォ' => 'オ',
        'ャ' => 'ヤ',
        'ュ' => 'ユ',
        'ョ' => 'ヨ',
        'ッ' => 'ツ',
        'ヮ' => 'ワ',
        _ => ch,
    }
}

/// 入力を正規化する: 空白除去＋ひらがな→カタカナ。
fn normalize_word(raw: Option<&str>) -> Option<String> {
    let raw = raw?;
    let stripped: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    if stripped.is_empty() {
        return None;
    }
    let mut out = String::new();
    for ch in stripped.chars() {
        let code = ch as u32;
        if (0x3041..=0x3096).contains(&code) {
            out.push(char::from_u32(code + 0x60).unwrap_or(ch));
        } else {
            out.push(ch);
        }
    }
    Some(out)
}

/// 単語の形式チェック（カタカナ・長音のみ、2〜10文字）。
fn is_valid_word_form(word: &str) -> bool {
    let len = word.chars().count();
    (2..=10).contains(&len)
        && word
            .chars()
            .all(|c| ('ァ'..='ヶ').contains(&c) || c == 'ー')
}

/// しりとりの接続に使う最後の文字。末尾の「ー」を取り除き、小さい文字は大きく読み替える。
fn shiritori_tail(word: &str) -> String {
    let mut chars: Vec<char> = word.chars().collect();
    while chars.len() > 1 && chars[chars.len() - 1] == 'ー' {
        chars.pop();
    }
    let last = chars[chars.len() - 1];
    small_to_large(last).to_string()
}

fn is_bank_word(word: &str) -> bool {
    SHIRITORI_WORDS.contains(&word)
}

fn seat_list(state: &Value, key: &str) -> Vec<i64> {
    state[key]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default()
}

fn is_alive(state: &Value, seat: i64) -> bool {
    !seat_list(state, "eliminated").contains(&seat)
        && !seat_list(state, "leftSeats").contains(&seat)
}

fn alive_seats(state: &Value) -> Vec<i64> {
    state["players"]
        .as_array()
        .map(|ps| {
            ps.iter()
                .filter_map(|p| p["seat"].as_i64())
                .filter(|s| is_alive(state, *s))
                .collect()
        })
        .unwrap_or_default()
}

/// players の並び順で seat の次に生存している seat（原本は seat 番号の循環と等価）。
fn next_alive(state: &Value, seat: i64) -> i64 {
    let players: Vec<i64> = state["players"]
        .as_array()
        .map(|ps| ps.iter().filter_map(|p| p["seat"].as_i64()).collect())
        .unwrap_or_default();
    let n = players.len();
    if n == 0 {
        return seat;
    }
    let start = players.iter().position(|s| *s == seat).unwrap_or(0);
    for step in 1..=n {
        let s = players[(start + step) % n];
        if is_alive(state, s) {
            return s;
        }
    }
    seat
}

/// 生存が1人以下なら終局にする。変化があれば true。
fn settle_end(draft: &mut Value) -> bool {
    let alive = alive_seats(draft);
    if alive.len() > 1 {
        return false;
    }
    draft["finished"] = json!(true);
    draft["winner"] = match alive.first() {
        Some(s) => json!(s),
        None => Value::Null,
    };
    true
}

/// 手番を次の生存者へ進め、制限時間をリセットする。
fn advance_turn(draft: &mut Value, now: i64) {
    if settle_end(draft) {
        return;
    }
    let turn = draft["turn"].as_i64().unwrap_or(0);
    draft["turn"] = json!(next_alive(draft, turn));
    draft["turnEndsAt"] = json!(now + SHIRITORI_TURN_MS);
}

impl OnlineGame for Shiritori {
    fn id(&self) -> &'static str {
        "shiritori"
    }
    fn title(&self) -> &'static str {
        "しりとり"
    }
    fn min_players(&self) -> usize {
        2
    }
    fn max_players(&self) -> usize {
        6
    }
    fn cpu_supported(&self) -> bool {
        false
    }
    fn chat_enabled(&self) -> bool {
        false
    }

    fn create_state(
        &self,
        players: &[SeatInfo],
        _options: &Value,
        _rng: Rng,
    ) -> Result<Value, String> {
        if players.len() < 2 || players.len() > 6 {
            return Err("しりとりは2〜6人で遊びます".to_string());
        }
        let mut sorted: Vec<SeatInfo> = players.to_vec();
        sorted.sort_by_key(|p| p.seat);
        let first = sorted[0].seat;
        Ok(json!({
            "players": serde_json::to_value(&sorted).unwrap(),
            "turn": first,
            "turnEndsAt": now_ms() + SHIRITORI_TURN_MS,
            "requiredStart": null,
            "history": [],
            "used": [],
            "eliminated": [],
            "leftSeats": [],
            "finished": false,
            "winner": null,
            "lastEvent": null,
        }))
    }

    fn apply_action(
        &self,
        state: &Value,
        seat: i64,
        action: &Value,
        _rng: Rng,
    ) -> Result<Value, String> {
        if state["finished"].as_bool().unwrap_or(false) {
            return Err("ゲームは終了しています".to_string());
        }
        let n = state["players"]
            .as_array()
            .map(|a| a.len() as i64)
            .unwrap_or(0);
        if seat < 0 || seat >= n {
            return Err("不正な席です".to_string());
        }
        if !action.is_object() || action["type"].as_str() != Some("submit") {
            return Err("不正なアクションです".to_string());
        }
        if !is_alive(state, seat) {
            return Err("既に脱落しています".to_string());
        }
        if seat != state["turn"].as_i64().unwrap_or(-1) {
            return Err("あなたの番ではありません".to_string());
        }
        let now = now_ms();
        if now > state["turnEndsAt"].as_i64().unwrap_or(i64::MAX) {
            return Err("制限時間を過ぎています".to_string());
        }
        let word = normalize_word(action["word"].as_str());
        let Some(word) = word else {
            return Err("カタカナの単語（2〜10文字）で入力してください".to_string());
        };
        if !is_valid_word_form(&word) {
            return Err("カタカナの単語（2〜10文字）で入力してください".to_string());
        }
        if !is_bank_word(&word) {
            return Err("単語バンクにない言葉です".to_string());
        }
        if state["used"]
            .as_array()
            .map(|a| a.iter().any(|v| v.as_str() == Some(word.as_str())))
            .unwrap_or(false)
        {
            return Err("その単語はもう使われています".to_string());
        }
        if let Some(required) = state["requiredStart"].as_str() {
            if word.chars().next().map(|c| c.to_string()) != Some(required.to_string()) {
                return Err(format!("「{}」から始まる単語を出してください", required));
            }
        }
        let mut next = state.clone();
        let foul = word.ends_with('ン');
        next["history"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "seat": seat, "word": word, "foul": foul }));
        next["used"].as_array_mut().unwrap().push(json!(word));
        if foul {
            next["eliminated"].as_array_mut().unwrap().push(json!(seat));
            next["lastEvent"] = json!({ "kind": "n-foul", "seat": seat, "word": word });
        } else {
            next["requiredStart"] = json!(shiritori_tail(&word));
            next["lastEvent"] = json!({ "kind": "word", "seat": seat, "word": word });
        }
        advance_turn(&mut next, now);
        Ok(next)
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        let finished = state["finished"].as_bool().unwrap_or(false);
        let turn = state["turn"].as_i64().unwrap_or(0);
        let left = seat_list(state, "leftSeats");
        let view_players: Vec<Value> = state["players"]
            .as_array()
            .map(|ps| {
                ps.iter()
                    .map(|p| {
                        let pseat = p["seat"].as_i64().unwrap_or(0);
                        json!({
                            "seat": pseat,
                            "name": p["name"],
                            "alive": is_alive(state, pseat),
                            "left": left.contains(&pseat),
                            "isTurn": !finished && turn == pseat,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        json!({
            "phase": if finished { "finished" } else { "playing" },
            "turn": turn,
            "turnEndsAt": if finished { Value::Null } else { state["turnEndsAt"].clone() },
            "requiredStart": state["requiredStart"],
            "history": state["history"],
            "you": {
                "seat": seat,
                "alive": is_alive(state, seat),
                "left": left.contains(&seat),
                "isTurn": !finished && turn == seat,
            },
            "players": view_players,
            "finished": finished,
            "winner": state["winner"],
            "lastEvent": state["lastEvent"],
            "playersInfo": state["players"],
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        if obj.get("type")?.as_str()? != "submit" {
            return None;
        }
        let word = obj.get("word")?.as_str()?;
        if word.is_empty() || word.chars().count() > 40 {
            return None;
        }
        Some(json!({ "type": "submit", "word": word }))
    }

    fn phase_of(&self, state: &Value) -> String {
        if state["finished"].as_bool().unwrap_or(false) {
            "finished".to_string()
        } else {
            "playing".to_string()
        }
    }

    fn is_finished(&self, state: &Value) -> bool {
        state["finished"].as_bool().unwrap_or(false)
    }

    fn on_player_left(&self, state: &Value, seat: i64) -> Option<Result<Value, String>> {
        let n = state["players"]
            .as_array()
            .map(|a| a.len() as i64)
            .unwrap_or(0);
        if seat < 0 || seat >= n {
            return Some(Err("不正な席です".to_string()));
        }
        if state["finished"].as_bool().unwrap_or(false) {
            return Some(Ok(state.clone()));
        }
        if !is_alive(state, seat) {
            return Some(Ok(state.clone()));
        }
        let mut next = state.clone();
        next["leftSeats"].as_array_mut().unwrap().push(json!(seat));
        next["lastEvent"] = json!({ "kind": "left", "seat": seat });
        if !settle_end(&mut next) && next["turn"].as_i64() == Some(seat) {
            next["turn"] = json!(next_alive(&next, seat));
            next["turnEndsAt"] = json!(now_ms() + SHIRITORI_TURN_MS);
        }
        Some(Ok(next))
    }

    fn tick(&self, state: &Value, now: i64) -> Option<Value> {
        if state["finished"].as_bool().unwrap_or(false) {
            return None;
        }
        if now < state["turnEndsAt"].as_i64().unwrap_or(i64::MAX) {
            return None;
        }
        let mut next = state.clone();
        let victim = next["turn"].as_i64().unwrap_or(0);
        next["eliminated"]
            .as_array_mut()
            .unwrap()
            .push(json!(victim));
        next["lastEvent"] = json!({ "kind": "timeout", "seat": victim });
        advance_turn(&mut next, now);
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn players(n: usize) -> Vec<SeatInfo> {
        (0..n)
            .map(|i| SeatInfo {
                seat: i as i64,
                name: format!("P{}", i),
            })
            .collect()
    }

    fn zero_rng() -> impl FnMut() -> f64 {
        || 0.0
    }

    #[test]
    fn helpers_match_original() {
        assert_eq!(normalize_word(Some("あいす")), Some("アイス".to_string()));
        assert_eq!(
            normalize_word(Some(" ア イ ス ")),
            Some("アイス".to_string())
        );
        assert_eq!(normalize_word(Some("")), None);
        assert_eq!(shiritori_tail("コーヒー"), "ヒ");
        assert_eq!(shiritori_tail("キツツキ"), "キ");
        assert!(is_valid_word_form("アイス"));
        assert!(!is_valid_word_form("ア"));
        assert!(is_bank_word("アイス"));
        assert!(!is_bank_word("アイスクリームケーキ"));
    }

    #[test]
    fn play_chain_and_turn_advance() {
        let mut rng = zero_rng();
        let mut state = SHIRITORI
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(state["turn"], json!(0));
        assert_eq!(state["requiredStart"], Value::Null);
        state["turnEndsAt"] = json!(now_ms() + 60000);
        let next = SHIRITORI
            .apply_action(
                &state,
                0,
                &json!({"type": "submit", "word": "あいす"}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(next["requiredStart"], json!("ス"));
        assert_eq!(next["turn"], json!(1));
        assert_eq!(next["history"][0]["word"], json!("アイス"));
        // 次は「ス」から始まる単語（スシ）。
        let next2 = SHIRITORI
            .apply_action(
                &next,
                1,
                &json!({"type": "submit", "word": "スシ"}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(next2["requiredStart"], json!("シ"));
        assert_eq!(next2["turn"], json!(0));
    }

    #[test]
    fn errors_match_original() {
        let mut rng = zero_rng();
        let mut state = SHIRITORI
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        state["turnEndsAt"] = json!(now_ms() + 60000);
        assert_eq!(
            SHIRITORI
                .apply_action(
                    &state,
                    1,
                    &json!({"type": "submit", "word": "アイス"}),
                    &mut rng
                )
                .unwrap_err(),
            "あなたの番ではありません"
        );
        assert_eq!(
            SHIRITORI
                .apply_action(
                    &state,
                    0,
                    &json!({"type": "submit", "word": "バナナジュース"}),
                    &mut rng
                )
                .unwrap_err(),
            "単語バンクにない言葉です"
        );
        let state = SHIRITORI
            .apply_action(
                &state,
                0,
                &json!({"type": "submit", "word": "アイス"}),
                &mut rng,
            )
            .unwrap();
        // 使用済み単語は開始文字チェックより先に弾かれる（原本の順序）。
        assert_eq!(
            SHIRITORI
                .apply_action(
                    &state,
                    1,
                    &json!({"type": "submit", "word": "アイス"}),
                    &mut rng
                )
                .unwrap_err(),
            "その単語はもう使われています"
        );
        assert_eq!(
            SHIRITORI
                .apply_action(
                    &state,
                    1,
                    &json!({"type": "submit", "word": "アメ"}),
                    &mut rng
                )
                .unwrap_err(),
            "「ス」から始まる単語を出してください"
        );
    }

    #[test]
    fn n_foul_eliminates_and_ends_two_player_game() {
        let mut rng = zero_rng();
        let mut state = SHIRITORI
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        state["turnEndsAt"] = json!(now_ms() + 60000);
        // エアコンは「ン」で終わる。
        let next = SHIRITORI
            .apply_action(
                &state,
                0,
                &json!({"type": "submit", "word": "エアコン"}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(next["finished"], json!(true));
        assert_eq!(next["winner"], json!(1));
        assert_eq!(next["lastEvent"]["kind"], json!("n-foul"));
        assert_eq!(next["requiredStart"], Value::Null);
    }

    #[test]
    fn tick_timeout_eliminates() {
        let mut rng = zero_rng();
        let state = SHIRITORI
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        let ends = state["turnEndsAt"].as_i64().unwrap();
        assert!(SHIRITORI.tick(&state, ends - 1).is_none());
        let next = SHIRITORI.tick(&state, ends).unwrap();
        assert_eq!(next["eliminated"], json!([0]));
        assert_eq!(next["turn"], json!(1));
        assert_eq!(next["lastEvent"], json!({"kind": "timeout", "seat": 0}));
    }

    #[test]
    fn player_count_error() {
        let mut rng = zero_rng();
        assert_eq!(
            SHIRITORI
                .create_state(&players(1), &Value::Null, &mut rng)
                .unwrap_err(),
            "しりとりは2〜6人で遊びます"
        );
    }
}
