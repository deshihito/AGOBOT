//! Discord 配線層（コマンド / View / イベント）。
//! 配置は src/logic と同じカテゴリ分け。ロジックは呼ばずに持たない。
pub mod action_source;
pub mod game;
pub mod general;
pub mod panel_open;
pub mod panel_v2;
// poise の prefix 引数パーサ生成コードが unreachable_code を出すため許可
#[allow(unreachable_code)]
pub mod help;
pub mod support;
pub mod vc;

use std::collections::{HashMap, HashSet};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::logic::game::hub::elo::EloStore;
use crate::logic::game::hub::party_ranking::PartyRanking;
use crate::logic::game::hub::prison::PrisonStore;
use crate::logic::game::hub::records::GameRecordsStore;
use crate::logic::general::omikuji::CooldownTracker;
use crate::shared::json_store::{DirtyFlush, JsonStore};

/// Bot 全体で共有する配線側の状態。
/// ロジック本体は持たず、クールダウンや開催中チャンネルの管理だけを行う。
pub struct Data {
    /// クールダウン計測用の単調時計の起点。
    started_at: Instant,
    /// おみくじの再投稿クールダウン（元: OmikujiCog の `_last_posted`）。
    pub omikuji_cooldowns: Mutex<CooldownTracker>,
    /// 価値観ゲージを開催中のチャンネル ID（元: Gauge.channels のキー）。
    pub gauge_active_channels: Mutex<HashSet<u64>>,
    /// 配線層の残高ストア（元: WalletCog / users テーブル）。
    /// env で BOT 自前 API が設定されていれば遠隔、無ければローカル台帳。
    pub wallet: Arc<crate::features::game::wallet::Wallet>,
    /// ゲーム記録の集計ストア（元: core/game/hub/game_records.py）。
    /// TODO: 保存（to_json 未移植）のため現状はメモリ上のみ。再起動で消える。
    pub game_records: Mutex<GameRecordsStore>,
    /// パーティーランキングの集計（元: core/game/hub/party_ranking.py）。
    /// リモート未接続（メモリ集計のみ）で動かす。
    pub party_ranking: Arc<Mutex<PartyRanking>>,
    /// 牢獄ストア（元: core/game/hub/prison.py）。逮捕の発生源は別機能側。
    pub prison: Mutex<PrisonStore>,
    /// じゃんけんの賭け金預かり台帳（元: EscrowLedger）。
    pub janken_escrow: Mutex<crate::features::game::janken::EscrowLedger>,
    /// じゃんけんの起動時返金を済ませたか（元: Janken._refunded）。
    pub janken_refunded: AtomicBool,
    /// 対局復旧スナップショットの保存先（元: core/game/hub/game_restore.py）。
    pub game_restore: Arc<Mutex<JsonStore>>,
    /// じゃんけんを開催中のチャンネル ID（元: Janken.games のキー）。
    pub janken_active_channels: Mutex<HashSet<u64>>,
    /// 神経衰弱を開催中のチャンネル ID（元: Shinkei.games のキー）。
    pub shinkei_active_channels: Arc<Mutex<HashSet<u64>>>,
    /// 究極の二択を開催中のチャンネル ID（元: TwoChoice.active）。
    pub twochoice_active_channels: Mutex<HashSet<u64>>,
    /// サーバーアシストの設定ストア（guild_settings を shared KV で保持）。
    /// EXP の VC tick タスクとも共有するため Arc（メソッド呼び出しは従来どおり）。
    pub guild_settings: Arc<support::GuildSettingsStore>,
    /// サーバーアシストの実行時状態（エントリ保存・クールダウン・ロック）。
    pub assist: support::AssistState,
    /// support 基盤・運用系の集約状態（バッチ BG）。
    pub support_ops: Arc<support::ops_state::SupportOpsState>,
    /// ギャンブル配線（slot/double/blackjack/bj_duel/dice、バッチ AL）。
    pub gambling: Mutex<crate::features::game::gambling::GamblingFeature>,
    /// 対戦ゲームの Elo レート（元: core/game/hub/elo.py）。リモート未接続。
    pub elo: Arc<Mutex<EloStore>>,
    /// 五目並べを開催中のチャンネル ID（元: Gomoku.games のキー）。
    pub gomoku_active_channels: Arc<Mutex<HashSet<u64>>>,
    /// 四目並べを開催中のチャンネル ID（元: Connect4.games のキー）。
    pub connect4_active_channels: Arc<Mutex<HashSet<u64>>>,
    /// オセロを開催中のチャンネル ID（元: Othello.games のキー）。
    pub othello_active_channels: Arc<Mutex<HashSet<u64>>>,
    /// 花火大会を開催中のチャンネル ID（元: Hanabi.games のキー）。
    pub hanabi_active_channels: Mutex<HashSet<u64>>,
    /// こいこいを開催中のチャンネル ID（元: Koikoi.games のキー）。
    pub koikoi_active_channels: Mutex<HashSet<u64>>,
    /// ババ抜きを開催中のチャンネル ID（元: Babanuki.games のキー）。
    pub babanuki_active_channels: Mutex<HashSet<u64>>,
    /// ダウトを開催中のチャンネル ID（元: Doubt.games のキー）。
    pub doubt_active_channels: Mutex<HashSet<u64>>,
    /// コードネームを開催中のチャンネル ID（元: Codenames.games のキー）。
    pub codenames_active_channels: Mutex<HashSet<u64>>,
    /// ライアーダイスを開催中のチャンネル ID（元: LiarDice.games のキー）。
    pub liardice_active_channels: Mutex<HashSet<u64>>,
    /// めんどうを開催中のチャンネル ID（元: Mendou.games のキー）。
    pub mendou_active_channels: Mutex<HashSet<u64>>,
    /// UNOを開催中のチャンネル ID（元: Uno.games のキー）。
    pub uno_active_channels: Mutex<HashSet<u64>>,
    /// 大富豪を開催中のチャンネル ID（元: Daifugo.games のキー）。
    pub daifugo_active_channels: Mutex<HashSet<u64>>,
    /// パーティゲームを開催中の (チャンネル ID, ゲーム ID)（バッチ AN）。
    /// 元: 各 Party Cog の channels dict。
    pub party_active_channels: Mutex<HashSet<(u64, &'static str)>>,
    /// 再起動復旧したセッション（バッチ AR）。キーはチャンネル ID。
    /// 対話は hub のステップ駆動で受ける。
    pub restored_games: Arc<Mutex<HashMap<u64, crate::features::game::hub::RestoredSlot>>>,
    /// フラッシュ暗算の回答待ち（元: Flash Cog の保留状態。バッチ AQ）。
    pub flash_pending: crate::features::game::flash::FlashPending,
    /// しりとりの開催中ゲーム（元: Shiritori Cog のチャンネル別ゲーム）。
    pub shiritori_games:
        Mutex<HashMap<u64, Arc<Mutex<crate::logic::game::shiritori::ShiritoriGame>>>>,
    /// ニョッキの開催中マッチ（元: Nyokki Cog のセッション）。
    pub nyokki_matches: Mutex<HashMap<u64, Arc<Mutex<crate::features::game::nyokki::NyokkiMatch>>>>,
    /// ポーカーのチップ台帳（元: ChipCustodyStore）。
    pub poker_custody: Mutex<crate::features::game::poker::ChipCustodyStore>,
    /// ポーカーの起動時返金を済ませたか（元: Poker._refunded）。
    pub poker_refunded: AtomicBool,
    /// ポーカーを開催中のチャンネル ID（元: Poker.games のキー）。
    pub poker_active_channels: Mutex<HashSet<u64>>,
    /// 人狼の開催中セッション（元: JinrouCog.games。バッチ AT）。
    /// 発言制限・役職確認・強制終了はこの索引経由でセッションを引く。
    /// 復旧タスクが所有権を持って対局を再開できるよう Arc 化（バッチ BY）。
    pub jinrou_sessions:
        Arc<Mutex<HashMap<u64, Arc<crate::features::game::jinrou::JinrouSession>>>>,
    /// 人狼のレート台帳（元: jinrou_ratings テーブル。ローカル JSON で代替）。
    /// 復旧タスク共有のため Arc 化（バッチ BY）。
    pub jinrou_ratings: Arc<Mutex<crate::features::game::jinrou::JinrouRatings>>,
    /// 進行中のグローバル人狼セッション（元: JinrouCog.games["global"]。
    /// バッチ BY）。他サーバーからの合流・発言中継の解決に使う。
    pub jinrou_global: Arc<Mutex<Option<Arc<crate::features::game::jinrou::JinrouSession>>>>,
    /// アイテム所持ストア（元: ItemsCog.store、バッチ AU）。
    /// 日報ドライバと共有するため Arc。
    pub items: Arc<Mutex<crate::features::general::items::ItemsFeature>>,
    /// 工房ストア（元: WorkshopCog.workshop_store、バッチ AU）。
    /// 日報ドライバと共有するため Arc。
    pub workshop: Arc<Mutex<crate::features::general::workshop::WorkshopFeature>>,
    /// マーケット（元: MarketCog.store、バッチ AU）。tick タスクと共有するため Arc。
    pub market: Arc<Mutex<crate::features::general::market::MarketFeature>>,
    /// 盗みの状態ストア（元: CirculationCog.steal_store、バッチ AU）。
    pub steal: Mutex<crate::features::general::circulation::StealFeature>,
    /// スターター／デイリーの受け取り記録（元: MoneyPanelCog の各ストア、バッチ AU）。
    pub money: Mutex<crate::features::general::money_panel::ClaimStores>,
    /// EXP ストア（元: exp の共有データ、バッチ AU）。VC tick タスクと共有するため Arc。
    pub exp: Arc<Mutex<crate::features::general::exp::ExpFeature>>,
    /// AI 配線（!ai / judgement / mood の実行層・設定ストア、バッチ AY）。
    pub ai: crate::features::general::ai::AiFeature,
    /// MIQ (引用画像) の実行時状態（元: core/general/miq/、バッチ AW）。
    pub miq: Mutex<crate::features::general::miq::MiqFeature>,
    /// VC 配線（Songbird 実行部、バッチ AZ）。タスクと共有するため Arc。
    pub vc: Arc<vc::VcState>,
    /// 採掘ストア（元: MiningCog、バッチ BE）。
    pub mining: Mutex<crate::features::general::mining::MiningFeature>,
    /// 宝くじストア（元: LotteryCog、バッチ BE）。
    pub lottery: Mutex<crate::features::general::lottery::LotteryFeature>,
    /// ガチャストア（元: GachaCog、バッチ BE）。
    pub gacha: Mutex<crate::features::game::gacha::GachaFeature>,
    /// クランストア（元: ClanCog、バッチ BE）。
    pub clan: Mutex<crate::features::game::clan::ClanFeature>,
    /// 抽選（giveaway）ストア（元: GiveawayCog、バッチ BE）。タイマーと共有するため Arc。
    pub giveaway: Arc<Mutex<crate::features::game::giveaway::GiveawayFeature>>,
    /// ビンゴ進行中セッション（チャンネル単位、バッチ BE）。
    pub bingo_sessions: Mutex<HashMap<u64, Arc<Mutex<crate::logic::game::bingo::BingoSession>>>>,
    /// ワードウルフ進行中セッション（チャンネル単位、元: CustomWordWolf.sessions）。
    /// 経過報告タイマーと共有するため Arc。
    pub wordwolf_sessions:
        Arc<Mutex<HashMap<u64, Arc<Mutex<crate::features::game::wordwolf::WordWolfRuntime>>>>>,
    /// NG ワード進行中セッション（チャンネル単位、バッチ BE）。
    pub ngword_games: Mutex<HashMap<u64, Arc<Mutex<crate::features::game::ngword::NgSession>>>>,
    /// ZetaModoki の状態（元: ZetaModoki Cog、バッチ BE）。
    pub zeta: Mutex<crate::features::game::zeta::ZetaFeature>,
    /// TRPG のキャラシートストア（元: trpg.store、バッチ BE）。
    pub trpg: Mutex<crate::features::game::trpg::TrpgFeature>,
    /// TRPG 進行中セッション（スレッド/チャンネル単位、バッチ BE）。
    pub trpg_sessions:
        Mutex<HashMap<u64, Arc<Mutex<crate::logic::game::trpg::session::TrpgSession>>>>,
    /// RTA 系ストア（bump RTA / ぬるぽ pending、バッチ BE）。
    pub rta: Mutex<crate::features::game::rta::RtaFeature>,
    /// 天気の実行時状態（元: WeatherCog、バッチ BF）。タスクと共有するため Arc。
    pub weather: Arc<Mutex<crate::features::general::weather::WeatherFeature>>,
    /// ニュース通知の実行時状態（元: NewsCog、バッチ BF）。タスクと共有するため Arc。
    pub news: Arc<Mutex<crate::features::general::news::NewsFeature>>,
    /// 植物栽培ストア（元: GardenCog.store、バッチ BF）。
    pub garden: Mutex<crate::features::general::garden::GardenFeature>,
    /// ロールショップの期限ストア（元: RoleShopCog.store、バッチ BF）。
    pub role_shop: Arc<Mutex<crate::features::general::role_shop::RoleShopFeature>>,
    /// fastHTML の実行時状態（元: FastHtmlCog、バッチ BF）。
    pub fast_html: Mutex<crate::features::general::fast_html::FastHtmlFeature>,
    /// 背景透過の実行時状態（元: BgCutoutCog、バッチ BF）。
    pub bg_cutout: Mutex<crate::features::general::bg_cutout::BgCutoutFeature>,
    /// meme の実行時状態（元: MemeCog、バッチ BF）。
    pub meme: Mutex<crate::features::general::meme::MemeFeature>,
    /// 生存確認（fujo）のストア（元: SeizonCog、バッチ BF）。タスクと共有するため Arc。
    pub seizon: Arc<Mutex<crate::features::general::seizon::SeizonFeature>>,
    /// /help の実行時状態（元: HelpCog、バッチ BI）。
    pub help: crate::features::help::HelpFeature,
    /// /help のカタログ（起動時に setup で1回だけ入れる、バッチ BI）。
    pub help_catalog: std::sync::OnceLock<crate::logic::help::help::Catalog>,
    /// コレクタで駆動中のルートパネルのメッセージ ID（バッチ BT）。
    /// panel_recovery が「生存中のパネル」を判定するために使う
    /// （Python 版 panel_recovery の ViewStore 確認相当）。
    pub live_panels: Mutex<HashSet<u64>>,
    /// 状態駆動で続行する /general パネルの状態（メッセージ ID 単位、
    /// バッチ BT）。コレクタ終了後・他パネルからの着地・復旧時に、
    /// グローバルハンドラがこの状態で操作を受け付ける。
    pub general_panels: Mutex<HashMap<u64, crate::logic::general::panel::GeneralPanelState>>,
    /// 状態駆動で続行する /vc パネルの状態（メッセージ ID 単位、
    /// バッチ BT）。(所有者, 選択中ジャンル)。
    pub vc_panels: Mutex<HashMap<u64, (u64, Option<String>)>>,
    /// 状態駆動で続行するゲームハブの状態（メッセージ ID 単位、
    /// バッチ BT）。
    pub game_panels: Mutex<HashMap<u64, crate::features::game::hub::PanelState>>,
    /// /quick 編集フローの保留中ターゲット（(ギルド, ユーザー) 単位、
    /// バッチ BT）。パネルの「決定」で確定する。
    pub pending_quick_edits:
        Mutex<HashMap<(u64, u64), crate::features::general::quick::PendingQuickEdit>>,
}

/// 復旧セッション（hub のステップ駆動と手番タイマー）が Data から必要とする
/// 共有状態の束。タイマータスクが所有できるよう Arc クローンで構成する。
#[derive(Clone)]
pub struct RestoreCtx {
    pub guild_settings: Arc<support::GuildSettingsStore>,
    pub game_restore: Arc<Mutex<JsonStore>>,
    pub party_ranking: Arc<Mutex<PartyRanking>>,
    pub elo: Arc<Mutex<EloStore>>,
    pub restored_games: Arc<Mutex<HashMap<u64, crate::features::game::hub::RestoredSlot>>>,
    pub shinkei_active_channels: Arc<Mutex<HashSet<u64>>>,
    pub gomoku_active_channels: Arc<Mutex<HashSet<u64>>>,
    pub connect4_active_channels: Arc<Mutex<HashSet<u64>>>,
    pub othello_active_channels: Arc<Mutex<HashSet<u64>>>,
}

impl Default for Data {
    fn default() -> Self {
        Self::new()
    }
}

impl Data {
    pub fn new() -> Self {
        Self {
            started_at: Instant::now(),
            omikuji_cooldowns: Mutex::new(CooldownTracker::new()),
            gauge_active_channels: Mutex::new(HashSet::new()),
            wallet: Arc::new(crate::features::game::wallet::Wallet::load_default()),
            game_records: Mutex::new(GameRecordsStore::new()),
            party_ranking: Arc::new(Mutex::new({
                // Python 版は各 Cog の import 時に register される。
                let mut ranking = PartyRanking::new(false);
                ranking.register(crate::features::game::janken::GAME_ID);
                ranking.register(crate::features::game::shinkei::GAME_ID);
                ranking.register(crate::features::game::gomoku::GAME_ID);
                ranking.register(crate::features::game::connect4::GAME_ID);
                ranking.register(crate::features::game::othello::GAME_ID);
                ranking.register(crate::features::game::majority::GAME_ID);
                ranking.register(crate::features::game::thirtyone::GAME_ID);
                ranking.register(crate::features::game::liequiz::GAME_ID);
                ranking.register(crate::features::game::insider::GAME_ID);
                ranking.register(crate::features::game::onenight::GAME_ID);
                ranking.register(crate::features::game::loveletter::GAME_ID);
                ranking.register(crate::features::game::wordwolf::GAME_ID);
                ranking.register(crate::features::game::quiz::GAME_ID);
                ranking.register(crate::features::game::poker::GAME_ID);
                ranking.register(crate::features::game::shogi::GAME_ID);
                ranking.register(crate::features::game::chess::GAME_ID);
                ranking.register(crate::features::game::wordle::GAME_ID);
                ranking.register(crate::features::game::cipher::GAME_ID);
                ranking.register(crate::features::game::hoshi::GAME_ID);
                ranking.register(crate::features::game::ruins::GAME_ID);
                ranking.register(crate::features::game::shiritori::GAME_ID);
                ranking.register(crate::features::game::jinrou::GAME_ID);
                ranking.register(crate::features::game::bingo::GAME_ID);
                ranking.register(crate::features::game::ngword::GAME_ID);
                ranking.register(crate::features::game::doubt::GAME_ID);
                ranking.register(crate::features::game::babanuki::GAME_ID);
                ranking.register(crate::features::game::daifugo::GAME_ID);
                ranking
            })),
            prison: Mutex::new(load_prison_store()),
            janken_escrow: Mutex::new(crate::features::game::janken::EscrowLedger::load()),
            janken_refunded: AtomicBool::new(false),
            game_restore: Arc::new(Mutex::new(JsonStore::load_with(
                crate::features::game::data_file("game_restore.json"),
                // game_restore のフラッシュ設定（5件 / 10秒）。
                DirtyFlush::new(5, std::time::Duration::from_secs(10)),
            ))),
            janken_active_channels: Mutex::new(HashSet::new()),
            shinkei_active_channels: Arc::new(Mutex::new(HashSet::new())),
            twochoice_active_channels: Mutex::new(HashSet::new()),
            guild_settings: Arc::new(support::GuildSettingsStore::new()),
            assist: support::AssistState::new(),
            gambling: Mutex::new(crate::features::game::gambling::GamblingFeature::load_default()),
            elo: Arc::new(Mutex::new(EloStore::new())),
            gomoku_active_channels: Arc::new(Mutex::new(HashSet::new())),
            connect4_active_channels: Arc::new(Mutex::new(HashSet::new())),
            othello_active_channels: Arc::new(Mutex::new(HashSet::new())),
            live_panels: Mutex::new(HashSet::new()),
            general_panels: Mutex::new(HashMap::new()),
            vc_panels: Mutex::new(HashMap::new()),
            game_panels: Mutex::new(HashMap::new()),
            pending_quick_edits: Mutex::new(HashMap::new()),
            hanabi_active_channels: Mutex::new(HashSet::new()),
            koikoi_active_channels: Mutex::new(HashSet::new()),
            babanuki_active_channels: Mutex::new(HashSet::new()),
            doubt_active_channels: Mutex::new(HashSet::new()),
            codenames_active_channels: Mutex::new(HashSet::new()),
            liardice_active_channels: Mutex::new(HashSet::new()),
            mendou_active_channels: Mutex::new(HashSet::new()),
            uno_active_channels: Mutex::new(HashSet::new()),
            daifugo_active_channels: Mutex::new(HashSet::new()),
            party_active_channels: Mutex::new(HashSet::new()),
            restored_games: Arc::new(Mutex::new(HashMap::new())),
            flash_pending: Mutex::new(HashMap::new()),
            shiritori_games: Mutex::new(HashMap::new()),
            nyokki_matches: Mutex::new(HashMap::new()),
            poker_custody: Mutex::new(crate::features::game::poker::ChipCustodyStore::load()),
            poker_refunded: AtomicBool::new(false),
            poker_active_channels: Mutex::new(HashSet::new()),
            jinrou_sessions: Arc::new(Mutex::new(HashMap::new())),
            jinrou_ratings: Arc::new(Mutex::new(
                crate::features::game::jinrou::JinrouRatings::load(),
            )),
            jinrou_global: Arc::new(Mutex::new(None)),
            items: Arc::new(Mutex::new(
                crate::features::general::items::ItemsFeature::load_default(),
            )),
            workshop: Arc::new(Mutex::new(
                crate::features::general::workshop::WorkshopFeature::load_default(),
            )),
            market: Arc::new(Mutex::new(
                crate::features::general::market::MarketFeature::load_default(),
            )),
            steal: Mutex::new(crate::features::general::circulation::StealFeature::load_default()),
            money: Mutex::new(crate::features::general::money_panel::ClaimStores::load_default()),
            exp: Arc::new(Mutex::new(
                crate::features::general::exp::ExpFeature::load_default(),
            )),
            ai: crate::features::general::ai::AiFeature::load_default(),
            miq: Mutex::new(crate::features::general::miq::MiqFeature::load_default()),
            vc: Arc::new(vc::VcState::new()),
            mining: Mutex::new(crate::features::general::mining::MiningFeature::load_default()),
            lottery: Mutex::new(crate::features::general::lottery::LotteryFeature::load_default()),
            gacha: Mutex::new(crate::features::game::gacha::GachaFeature::load_default()),
            clan: Mutex::new(crate::features::game::clan::ClanFeature::load_default()),
            giveaway: Arc::new(Mutex::new(
                crate::features::game::giveaway::GiveawayFeature::load_default(),
            )),
            bingo_sessions: Mutex::new(HashMap::new()),
            wordwolf_sessions: Arc::new(Mutex::new(HashMap::new())),
            ngword_games: Mutex::new(HashMap::new()),
            zeta: Mutex::new(crate::features::game::zeta::ZetaFeature::load_default()),
            trpg: Mutex::new(crate::features::game::trpg::TrpgFeature::load_default()),
            trpg_sessions: Mutex::new(HashMap::new()),
            rta: Mutex::new(crate::features::game::rta::RtaFeature::load_default()),
            weather: Arc::new(Mutex::new(
                crate::features::general::weather::WeatherFeature::load_default(),
            )),
            news: Arc::new(Mutex::new(
                crate::features::general::news::NewsFeature::load_default(),
            )),
            garden: Mutex::new(crate::features::general::garden::GardenFeature::load_default()),
            role_shop: Arc::new(Mutex::new(
                crate::features::general::role_shop::RoleShopFeature::load_default(),
            )),
            fast_html: Mutex::new(crate::features::general::fast_html::FastHtmlFeature::new()),
            bg_cutout: Mutex::new(crate::features::general::bg_cutout::BgCutoutFeature::new()),
            meme: Mutex::new(crate::features::general::meme::MemeFeature::new()),
            seizon: Arc::new(Mutex::new(
                crate::features::general::seizon::SeizonFeature::load_default(),
            )),
            support_ops: Arc::new(support::ops_state::SupportOpsState::new()),
            help: crate::features::help::HelpFeature::new(),
            help_catalog: std::sync::OnceLock::new(),
        }
    }

    /// 起動からの経過秒（Python 版 `time.monotonic()` と同じ単調時計の役割）。
    pub fn monotonic_now(&self) -> f64 {
        self.started_at.elapsed().as_secs_f64()
    }

    /// 復旧セッション用の共有状態の束を取り出す。
    pub fn restore_ctx(&self) -> RestoreCtx {
        RestoreCtx {
            guild_settings: self.guild_settings.clone(),
            game_restore: self.game_restore.clone(),
            party_ranking: self.party_ranking.clone(),
            elo: self.elo.clone(),
            restored_games: self.restored_games.clone(),
            shinkei_active_channels: self.shinkei_active_channels.clone(),
            gomoku_active_channels: self.gomoku_active_channels.clone(),
            connect4_active_channels: self.connect4_active_channels.clone(),
            othello_active_channels: self.othello_active_channels.clone(),
        }
    }
}

/// 逮捕ストアを data/prison.json から読む（元: prison.PrisonStore._load）。
/// 実装は hub 側（Json 型の変換を含む）。保存も hub の save_prison が担う。
fn load_prison_store() -> PrisonStore {
    crate::features::game::hub::load_prison_store()
}

/// 配線層共通のエラー型。
pub type Error = Box<dyn std::error::Error + Send + Sync>;
/// 配線層共通の poise コンテキスト。
pub type Context<'a> = poise::Context<'a, Data, Error>;
