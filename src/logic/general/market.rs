//! アゴトークン市場（為替レート＋市場プール＋売買）の計算。
//! 元: core/general/market/market.py
//!
//! 状態の保存（MarketStore の JSON 入出力）と AGO コインの実移動は対象外。
//! ここに置くのは市場状態の値オブジェクトと、その上での tick（レート生成）、
//! 見積もり、検証、売買の反映、OHLC 集計・移動平均だけ。
//! 時刻は Python 版の ISO 文字列の代わりに UNIX 秒で持つ（計算は同一）。

use rand::Rng;
use std::collections::BTreeMap;
use std::f64::consts::PI;

/// 取引対象トークンの名称。
pub const TOKEN_NAME: &str = "アゴトークン";
/// コインの単位表記。
pub const COIN_NAME: &str = "AGO";

/// レートのアンカー（1トークン = 100 AGO を基準に変動する）。
pub const ANCHOR_RATE: f64 = 100.0;
/// 絶対バンド（アンカーの 1/10 〜 10倍）。
pub const RATE_MIN: f64 = 10.0;
pub const RATE_MAX: f64 = 1000.0;

/// tick 間隔（秒）。レートはこの周期でのみ進む。
pub const TICK_SECONDS: i64 = 300;
/// 1 tick の基礎ボラティリティ（σ）。
pub const SIGMA: f64 = 0.003;
/// トレンドの再抽選確率と振幅（±0.1%/tick まで）。
pub const TREND_SWITCH_P: f64 = 0.005;
pub const TREND_MAX: f64 = 0.001;
/// ニュースの発生確率と衝撃の標準偏差（±3% 級）。
pub const NEWS_P: f64 = 0.003;
pub const NEWS_SD: f64 = 0.03;
/// ニュース文（プラス方向3種・マイナス方向3種）。
pub const NEWS_POSITIVE: [&str; 3] = [
    "アゴの目撃情報が急増している",
    "大口の買い注文が市場に入った",
    "アゴトークンの保有者が過去最多を更新",
];
pub const NEWS_NEGATIVE: [&str; 3] = [
    "アゴの目撃情報がぱったり途絶えた",
    "大口の売り注文が市場に入った",
    "市場全体に様子見ムードが広がった",
];

/// 売買フローによる価格インパクト（逓減型 tanh）。次回 tick に織り込む。
pub const IMPACT_COEF: f64 = 0.003;
pub const IMPACT_SCALE_AGA: f64 = 50_000.0;

/// バンド反発。バンド内（アンカーの 1/2〜2倍）は弱く、外では強める。
pub const BAND_K_BASE: f64 = 0.02;
pub const BAND_K_EXTRA: f64 = 0.08;
/// 1 tick の変動 clamp（±1.5%）。
pub const TICK_CLAMP: f64 = 0.015;
/// 1日の変動が ±10% を超えたら反発を強める。
pub const DAY_PULLBACK: f64 = 0.05;

/// 売買手数料（売買とも 1%）。半分は消却、半分はプールへ還流する。
pub const FEE_RATE: f64 = 0.01;
pub const FEE_BURN_SHARE: f64 = 0.5;

/// トークンの総発行量（固定・追加発行なし）。
pub const TOTAL_TOKEN_SUPPLY: f64 = 1_000_000.0;
/// プールの AGO 準備のシード額。
pub const POOL_SEED_AGA: i64 = 1_000_000;

/// 最低取引額（AGO）。トークンは小数 0.01 単位で保持する。
pub const MIN_TRADE_AGA: i64 = 10;
/// 1回の取引上限（プールの AGO 準備に対する割合）。
pub const TRADE_CAP_POOL_RATIO: f64 = 0.01;

/// サーキットブレーカー: 1時間で ±10% 超の変動、または準備率の下限割れで停止。
pub const BREAKER_1H_CHANGE: f64 = 0.10;
pub const BREAKER_HALT_SECONDS: i64 = 3600;
pub const POOL_MIN_RATIO: f64 = 0.05;

/// レート履歴の保持件数（5分 tick で約7日分）。
pub const HISTORY_KEEP: usize = 2016;

/// 1日の変動の軟上限（log(1.1)）。
fn day_soft_cap_log() -> f64 {
    1.1f64.ln()
}

/// トークン量を 0.01 単位へ切り捨てる（端数はプール側に残す）。
pub fn quantize_tokens(amount: f64) -> f64 {
    (amount * 100.0).floor() / 100.0
}

/// 売買が成立しない理由（ユーザ向け文言をそのまま持つ）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeError(pub String);

impl std::fmt::Display for TradeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
impl std::error::Error for TradeError {}

/// レート履歴の1件（時刻は UNIX 秒）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HistoryEntry {
    pub t: i64,
    pub rate: f64,
    pub volume: f64,
}

/// 市場状態（Python 版 MarketStore の状態 dict に対応する値オブジェクト）。
#[derive(Debug, Clone, PartialEq)]
pub struct MarketState {
    pub rate: f64,
    pub trend: f64,
    /// JST の日付キー（"YYYY-MM-DD"）。
    pub day_key: String,
    pub day_open_rate: f64,
    pub pool_aga: i64,
    pub pool_token: f64,
    pub burned_aga: i64,
    pub net_flow_aga: f64,
    pub last_news: String,
    pub halt_until: Option<i64>,
    pub halt_reason: String,
    pub balances: BTreeMap<String, f64>,
    pub history: Vec<HistoryEntry>,
}

impl MarketState {
    /// 初期状態（Python 版 _empty_state）。
    pub fn new(day_key: &str) -> Self {
        Self {
            rate: ANCHOR_RATE,
            trend: 0.0,
            day_key: day_key.to_string(),
            day_open_rate: ANCHOR_RATE,
            pool_aga: POOL_SEED_AGA,
            pool_token: TOTAL_TOKEN_SUPPLY,
            burned_aga: 0,
            net_flow_aga: 0.0,
            last_news: String::new(),
            halt_until: None,
            halt_reason: String::new(),
            balances: BTreeMap::new(),
            history: Vec::new(),
        }
    }

    pub fn token_balance(&self, user_id: &str) -> f64 {
        self.balances.get(user_id).copied().unwrap_or(0.0)
    }

    /// 1回の取引上限（プールの AGO 準備に対する比率）。
    /// cap_ratio は上限比率の上書き（優待パス等のアイテム効果）。
    pub fn trade_cap_aga(&self, cap_ratio: Option<f64>) -> i64 {
        let ratio = cap_ratio.unwrap_or(TRADE_CAP_POOL_RATIO);
        (self.pool_aga as f64 * ratio) as i64
    }

    /// 全体停止中かどうかと理由。期限切れの停止は解除する（Python 版と同じ）。
    pub fn halt_status(&mut self, now: i64) -> (bool, String) {
        if let Some(until) = self.halt_until {
            if now < until {
                let reason = if self.halt_reason.is_empty() {
                    "取引を一時停止しています。".to_string()
                } else {
                    self.halt_reason.clone()
                };
                return (true, reason);
            }
            self.halt_until = None;
            self.halt_reason = String::new();
        }
        (false, String::new())
    }

    /// 片側停止の理由を返す（停止でなければ None）。全体停止も含む。
    pub fn side_halt(&mut self, side: &str, now: i64) -> Option<String> {
        let (halted, reason) = self.halt_status(now);
        if halted {
            return Some(reason);
        }
        if side == "buy" && self.pool_token < TOTAL_TOKEN_SUPPLY * POOL_MIN_RATIO {
            return Some(
                "市場プールのトークン準備が不足しているため、買う操作を一時停止しています。"
                    .to_string(),
            );
        }
        if side == "sell" && (self.pool_aga as f64) < POOL_SEED_AGA as f64 * POOL_MIN_RATIO {
            return Some(
                "市場プールのコイン準備が不足しているため、売る操作を一時停止しています。"
                    .to_string(),
            );
        }
        None
    }

    /// レートを1 tick 進める（時刻駆動でのみ呼ぶこと）。新しいレートを返す。
    /// today_key は now の JST 日付キー（日付が変われば day_open_rate を更新）。
    pub fn tick<R: Rng>(&mut self, rng: &mut R, now: i64, today_key: &str) -> f64 {
        if self.day_key != today_key {
            self.day_key = today_key.to_string();
            self.day_open_rate = self.rate;
        }

        if rng.gen::<f64>() < TREND_SWITCH_P {
            self.trend = rng.gen_range(-TREND_MAX..TREND_MAX);
        }
        let mut change = gauss(rng, 0.0, SIGMA) + self.trend;

        let mut news = "";
        if rng.gen::<f64>() < NEWS_P {
            let shock = gauss(rng, 0.0, NEWS_SD);
            change += shock;
            let table = if shock >= 0.0 {
                &NEWS_POSITIVE
            } else {
                &NEWS_NEGATIVE
            };
            news = table[rng.gen_range(0..table.len())];
        }

        let net = self.net_flow_aga;
        change += IMPACT_COEF * (net / IMPACT_SCALE_AGA).tanh();
        let volume = net.abs();
        self.net_flow_aga = 0.0;

        let dev = (self.rate / ANCHOR_RATE).ln();
        let ln2 = 2.0f64.ln();
        let k = if dev.abs() < ln2 {
            BAND_K_BASE
        } else {
            BAND_K_BASE + BAND_K_EXTRA * (dev.abs() - ln2)
        };
        change -= k * dev;

        let day_dev = (self.rate / self.day_open_rate).ln();
        if day_dev.abs() > day_soft_cap_log() {
            change -= DAY_PULLBACK * day_dev;
        }

        change = change.clamp(-TICK_CLAMP, TICK_CLAMP);
        self.rate = (self.rate * change.exp()).clamp(RATE_MIN, RATE_MAX);
        if !news.is_empty() {
            self.last_news = news.to_string();
        }

        self.history.push(HistoryEntry {
            t: now,
            rate: self.rate,
            volume,
        });
        if self.history.len() > HISTORY_KEEP {
            let excess = self.history.len() - HISTORY_KEEP;
            self.history.drain(0..excess);
        }

        self.check_breaker(now);
        self.rate
    }

    /// サーキットブレーカー判定（1時間で ±10% 超の変動で1時間停止）。
    fn check_breaker(&mut self, now: i64) {
        if self.halt_until.is_some() {
            return;
        }
        let hour_ago = now - 3600;
        let mut reference: Option<f64> = None;
        for entry in self.history.iter().rev() {
            if entry.t <= hour_ago {
                reference = Some(entry.rate);
                break;
            }
        }
        if let Some(reference) = reference {
            if reference != 0.0 {
                let change_1h = self.rate / reference - 1.0;
                if change_1h.abs() > BREAKER_1H_CHANGE {
                    self.halt_until = Some(now + BREAKER_HALT_SECONDS);
                    self.halt_reason = format!(
                        "1時間でレートが {:+.1}% 変動したため、サーキットブレーカーで取引を一時停止しています。",
                        change_1h * 100.0
                    );
                }
            }
        }
    }

    /// aga_amount AGO で買える量の見積もり（状態は変えない）。
    pub fn quote_buy(&self, aga_amount: i64, fee_rate: Option<f64>) -> BuyQuote {
        quote_buy(self.rate, aga_amount, fee_rate)
    }

    /// トークンを売った場合の見積もり（状態は変えない）。
    pub fn quote_sell(&self, token_amount: f64, fee_rate: Option<f64>) -> SellQuote {
        quote_sell(self.rate, token_amount, fee_rate)
    }

    pub fn validate_buy(
        &mut self,
        aga_amount: i64,
        now: i64,
        fee_rate: Option<f64>,
        cap_ratio: Option<f64>,
    ) -> Result<(), TradeError> {
        if aga_amount < MIN_TRADE_AGA {
            return Err(TradeError(format!(
                "最低取引額は {MIN_TRADE_AGA} AGO です。"
            )));
        }
        if let Some(reason) = self.side_halt("buy", now) {
            return Err(TradeError(reason));
        }
        if aga_amount > self.trade_cap_aga(cap_ratio) {
            return Err(TradeError(
                "1回の取引上限を超えています。金額を下げてください。".to_string(),
            ));
        }
        let quote = self.quote_buy(aga_amount, fee_rate);
        if quote.tokens <= 0.0 {
            return Err(TradeError("購入金額が小さすぎます。".to_string()));
        }
        if quote.tokens > self.pool_token {
            return Err(TradeError(
                "市場プールのトークンが不足しています。".to_string(),
            ));
        }
        Ok(())
    }

    pub fn validate_sell(
        &mut self,
        user_id: &str,
        token_amount: f64,
        now: i64,
        fee_rate: Option<f64>,
        cap_ratio: Option<f64>,
    ) -> Result<(), TradeError> {
        let token_amount = quantize_tokens(token_amount);
        if token_amount <= 0.0 {
            return Err(TradeError(format!(
                "{TOKEN_NAME}の数量を正しく入力してください。"
            )));
        }
        if let Some(reason) = self.side_halt("sell", now) {
            return Err(TradeError(reason));
        }
        if self.token_balance(user_id) < token_amount {
            return Err(TradeError(format!("{TOKEN_NAME}が不足しています。")));
        }
        let quote = self.quote_sell(token_amount, fee_rate);
        if quote.gross_aga < MIN_TRADE_AGA {
            return Err(TradeError(format!(
                "最低取引額は {MIN_TRADE_AGA} AGO です。"
            )));
        }
        if quote.gross_aga > self.trade_cap_aga(cap_ratio) {
            return Err(TradeError(
                "1回の取引上限を超えています。数量を下げてください。".to_string(),
            ));
        }
        if quote.net_aga > self.pool_aga {
            return Err(TradeError(
                "市場プールのコインが不足しています。".to_string(),
            ));
        }
        Ok(())
    }

    /// 検証済みの買いをプールとユーザ残高へ反映する（コインの実移動は呼び出し側）。
    pub fn apply_buy(
        &mut self,
        user_id: &str,
        aga_amount: i64,
        fee_rate: Option<f64>,
    ) -> Result<BuyResult, TradeError> {
        let quote = self.quote_buy(aga_amount, fee_rate);
        let burn = fee_burn(quote.fee);
        if quote.tokens > self.pool_token {
            return Err(TradeError(
                "市場プールのトークンが不足しています。".to_string(),
            ));
        }
        self.pool_token -= quote.tokens;
        self.pool_aga += aga_amount - burn;
        self.burned_aga += burn;
        self.net_flow_aga += quote.net_aga as f64;
        *self.balances.entry(user_id.to_string()).or_insert(0.0) += quote.tokens;
        Ok(BuyResult {
            quote,
            burned: burn,
            balance: self.token_balance(user_id),
        })
    }

    /// 検証済みの売りをプールとユーザ残高へ反映する。
    pub fn apply_sell(
        &mut self,
        user_id: &str,
        token_amount: f64,
        fee_rate: Option<f64>,
    ) -> Result<SellResult, TradeError> {
        let token_amount = quantize_tokens(token_amount);
        let quote = self.quote_sell(token_amount, fee_rate);
        let burn = fee_burn(quote.fee);
        if self.token_balance(user_id) < token_amount {
            return Err(TradeError(format!("{TOKEN_NAME}が不足しています。")));
        }
        let balance = self.token_balance(user_id) - token_amount;
        if balance <= 0.0 {
            self.balances.remove(user_id);
        } else {
            self.balances.insert(user_id.to_string(), balance);
        }
        self.pool_token += token_amount;
        self.pool_aga -= quote.net_aga + burn;
        self.burned_aga += burn;
        self.net_flow_aga -= quote.gross_aga as f64;
        Ok(SellResult {
            quote,
            burned: burn,
            balance: self.token_balance(user_id),
        })
    }

    /// apply_sell の巻き戻し（コイン付与に失敗したとき用）。
    pub fn rollback_sell(&mut self, user_id: &str, token_amount: f64, result: &SellResult) {
        let token_amount = quantize_tokens(token_amount);
        *self.balances.entry(user_id.to_string()).or_insert(0.0) += token_amount;
        self.pool_token -= token_amount;
        self.pool_aga += result.quote.net_aga + result.burned;
        self.burned_aga -= result.burned;
        self.net_flow_aga += result.quote.gross_aga as f64;
    }

    /// 外部（WorldBox の旧アイテム版トークン）からの 1:1 変換。
    /// 新規発行はせず市場プールから移すため総量の保存則は保たれる。
    pub fn apply_convert(
        &mut self,
        user_id: &str,
        tokens: f64,
    ) -> Result<ConvertResult, TradeError> {
        let tokens = quantize_tokens(tokens);
        if tokens <= 0.0 {
            return Err(TradeError(format!(
                "{TOKEN_NAME}の数量を正しく入力してください。"
            )));
        }
        if tokens > self.pool_token {
            return Err(TradeError(
                "市場プールのトークンが不足しています。".to_string(),
            ));
        }
        self.pool_token -= tokens;
        *self.balances.entry(user_id.to_string()).or_insert(0.0) += tokens;
        Ok(ConvertResult {
            tokens,
            balance: self.token_balance(user_id),
        })
    }
}

/// 正規分布の乱数（Box-Muller 法。Python 版 random.gauss と乱数列は一致しない）。
pub fn gauss<R: Rng>(rng: &mut R, mean: f64, sd: f64) -> f64 {
    let u1 = 1.0 - rng.gen::<f64>(); // (0, 1]
    let u2 = rng.gen::<f64>();
    let z = (-2.0 * u1.ln()).sqrt() * (2.0 * PI * u2).cos();
    mean + z * sd
}

/// 手数料のうち消却される分（半分、切り捨て）。
pub fn fee_burn(fee: i64) -> i64 {
    (fee as f64 * FEE_BURN_SHARE) as i64
}

/// 買い見積もり。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BuyQuote {
    pub rate: f64,
    pub fee: i64,
    pub net_aga: i64,
    pub tokens: f64,
}

/// aga_amount AGO で買える量の見積もり（レート指定の純関数版）。
pub fn quote_buy(rate: f64, aga_amount: i64, fee_rate: Option<f64>) -> BuyQuote {
    let fee_rate = fee_rate.unwrap_or(FEE_RATE);
    let fee = (aga_amount as f64 * fee_rate) as i64;
    let net = aga_amount - fee;
    BuyQuote {
        rate,
        fee,
        net_aga: net,
        tokens: quantize_tokens(net as f64 / rate),
    }
}

/// 売り見積もり。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SellQuote {
    pub rate: f64,
    pub gross_aga: i64,
    pub fee: i64,
    pub net_aga: i64,
}

/// トークンを売った場合の見積もり（レート指定の純関数版）。
pub fn quote_sell(rate: f64, token_amount: f64, fee_rate: Option<f64>) -> SellQuote {
    let fee_rate = fee_rate.unwrap_or(FEE_RATE);
    let gross = (token_amount * rate) as i64;
    let fee = (gross as f64 * fee_rate) as i64;
    SellQuote {
        rate,
        gross_aga: gross,
        fee,
        net_aga: gross - fee,
    }
}

/// apply_buy の結果（見積もり＋消却量＋反映後の残高）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BuyResult {
    pub quote: BuyQuote,
    pub burned: i64,
    pub balance: f64,
}

/// apply_sell の結果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SellResult {
    pub quote: SellQuote,
    pub burned: i64,
    pub balance: f64,
}

/// apply_convert の結果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConvertResult {
    pub tokens: f64,
    pub balance: f64,
}

/// OHLC バケット（時刻は UNIX 秒）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OhlcBucket {
    pub t: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

/// レート履歴を OHLC＋出来高に集計する（過去 hours 時間分）。
/// tick が5分周期なので 1 tick = 1 バケット。始値は前バケットの終値で補う。
pub fn ohlc_buckets(history: &[HistoryEntry], hours: i64, now: i64) -> Vec<OhlcBucket> {
    let cutoff = now - hours * 3600;
    let mut buckets = Vec::new();
    let mut prev_close: Option<f64> = None;
    for entry in history {
        if entry.t < cutoff {
            continue;
        }
        let open = prev_close.unwrap_or(entry.rate);
        buckets.push(OhlcBucket {
            t: entry.t,
            open,
            high: open.max(entry.rate),
            low: open.min(entry.rate),
            close: entry.rate,
            volume: entry.volume,
        });
        prev_close = Some(entry.rate);
    }
    buckets
}

/// 移動平均（window 未満の区間は None）。
pub fn moving_average(values: &[f64], window: usize) -> Vec<Option<f64>> {
    let mut result = Vec::with_capacity(values.len());
    for i in 0..values.len() {
        if i + 1 < window {
            result.push(None);
        } else {
            result.push(Some(
                values[i + 1 - window..=i].iter().sum::<f64>() / window as f64,
            ));
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn quantize_floors_to_cents() {
        // Python 実測: 1.239→1.23 / 0.001→0.0 / 10.0→10.0。
        assert_eq!(quantize_tokens(1.239), 1.23);
        assert_eq!(quantize_tokens(0.001), 0.0);
        assert_eq!(quantize_tokens(10.0), 10.0);
        assert_eq!(quantize_tokens(0.999), 0.99);
    }

    #[test]
    fn quotes_at_anchor() {
        // レート100: 10000 AGO 買い → 手数料100、純額9900、99.0 トークン。
        let q = quote_buy(100.0, 10_000, None);
        assert_eq!(q.fee, 100);
        assert_eq!(q.net_aga, 9_900);
        assert_eq!(q.tokens, 99.0);
        // 99 トークン売り → 総額9900、手数料99、純額9801。
        let q = quote_sell(100.0, 99.0, None);
        assert_eq!(q.gross_aga, 9_900);
        assert_eq!(q.fee, 99);
        assert_eq!(q.net_aga, 9_801);
        // 手数料率の上書き（半額）。
        let q = quote_buy(100.0, 10_000, Some(0.005));
        assert_eq!(q.fee, 50);
        // 消却は手数料の半分（切り捨て）。
        assert_eq!(fee_burn(100), 50);
        assert_eq!(fee_burn(99), 49);
    }

    #[test]
    fn trade_cap_uses_pool_ratio() {
        let state = MarketState::new("2026-12-04");
        assert_eq!(state.trade_cap_aga(None), 10_000); // 1,000,000 × 1%
        assert_eq!(state.trade_cap_aga(Some(0.02)), 20_000); // 優待パス
    }

    #[test]
    fn apply_buy_sell_conserves_supply() {
        let mut state = MarketState::new("2026-12-04");
        let bought = state.apply_buy("u1", 10_000, None).unwrap();
        assert_eq!(bought.quote.tokens, 99.0);
        assert_eq!(bought.burned, 50);
        assert_eq!(state.pool_aga, 1_000_000 + 10_000 - 50);
        // 保存則: プール＋全ユーザ = 総発行量。
        let held: f64 = state.balances.values().sum();
        assert!((state.pool_token + held - TOTAL_TOKEN_SUPPLY).abs() < 1e-9);

        let sold = state.apply_sell("u1", 99.0, None).unwrap();
        assert_eq!(sold.quote.net_aga, 9_801);
        assert_eq!(sold.balance, 0.0);
        assert!(!state.balances.contains_key("u1"));
        let held: f64 = state.balances.values().sum();
        assert!((state.pool_token + held - TOTAL_TOKEN_SUPPLY).abs() < 1e-9);
    }

    #[test]
    fn rollback_sell_restores() {
        let mut state = MarketState::new("2026-12-04");
        state.apply_buy("u1", 10_000, None).unwrap();
        let before = state.clone();
        let sold = state.apply_sell("u1", 50.0, None).unwrap();
        state.rollback_sell("u1", 50.0, &sold);
        assert_eq!(state.pool_token, before.pool_token);
        assert_eq!(state.pool_aga, before.pool_aga);
        assert_eq!(state.burned_aga, before.burned_aga);
        assert_eq!(state.token_balance("u1"), before.token_balance("u1"));
    }

    #[test]
    fn validate_rejects_small_and_over_cap() {
        let mut state = MarketState::new("2026-12-04");
        let now = 1_700_000_000;
        assert_eq!(
            state.validate_buy(5, now, None, None).unwrap_err().0,
            "最低取引額は 10 AGO です。"
        );
        assert_eq!(
            state.validate_buy(10_001, now, None, None).unwrap_err().0,
            "1回の取引上限を超えています。金額を下げてください。"
        );
        assert!(state.validate_buy(10_000, now, None, None).is_ok());
        // 持っていないトークンは売れない。
        assert_eq!(
            state
                .validate_sell("u1", 1.0, now, None, None)
                .unwrap_err()
                .0,
            format!("{TOKEN_NAME}が不足しています。")
        );
    }

    #[test]
    fn tick_stays_within_absolute_band_and_clamp() {
        let mut state = MarketState::new("2026-12-04");
        let mut rng = StdRng::seed_from_u64(42);
        let mut prev = state.rate;
        for i in 0..2000 {
            let rate = state.tick(&mut rng, 1_700_000_000 + i * TICK_SECONDS, "2026-12-04");
            assert!((RATE_MIN..=RATE_MAX).contains(&rate));
            // 1 tick の変動は clamp ±1.5%（バンド境界での丸めを除き）。
            let change = (rate / prev).ln();
            assert!(change.abs() <= TICK_CLAMP + 1e-9, "change {change}");
            prev = rate;
        }
        assert_eq!(state.history.len(), HISTORY_KEEP.min(2000));
    }

    #[test]
    fn tick_day_rollover_resets_open() {
        let mut state = MarketState::new("2026-12-04");
        state.rate = 123.0;
        let mut rng = StdRng::seed_from_u64(1);
        state.tick(&mut rng, 1_700_000_000, "2026-12-05");
        assert_eq!(state.day_key, "2026-12-05");
        assert_eq!(state.day_open_rate, 123.0);
    }

    #[test]
    fn breaker_halts_after_1h_spike() {
        let mut state = MarketState::new("2026-12-04");
        let now = 1_700_000_000;
        state.history.push(HistoryEntry {
            t: now - 7200,
            rate: 100.0,
            volume: 0.0,
        });
        state.rate = 120.0; // 1時間前比 +20%
        state.check_breaker(now);
        assert_eq!(state.halt_until, Some(now + BREAKER_HALT_SECONDS));
        let (halted, reason) = state.halt_status(now);
        assert!(halted);
        assert!(reason.contains("サーキットブレーカー"));
        // 期限が過ぎれば解除される。
        let (halted, _) = state.halt_status(now + BREAKER_HALT_SECONDS + 1);
        assert!(!halted);
    }

    #[test]
    fn side_halt_on_pool_shortage() {
        let mut state = MarketState::new("2026-12-04");
        state.pool_token = TOTAL_TOKEN_SUPPLY * 0.04; // 5% 未満
        assert!(state.side_halt("buy", 1_700_000_000).is_some());
        assert!(state.side_halt("sell", 1_700_000_000).is_none());
    }

    #[test]
    fn ohlc_and_moving_average_match_python() {
        let now = 1_700_000_000;
        let history = vec![
            HistoryEntry {
                t: now - 6 * 3600,
                rate: 90.0,
                volume: 1.0,
            }, // 範囲外（5時間より前）
            HistoryEntry {
                t: now - 300,
                rate: 100.0,
                volume: 5.0,
            },
            HistoryEntry {
                t: now,
                rate: 110.0,
                volume: 7.0,
            },
        ];
        let buckets = ohlc_buckets(&history, 5, now);
        assert_eq!(buckets.len(), 2);
        assert_eq!(buckets[0].open, 100.0); // 初回は自レートが始値
        assert_eq!(buckets[1].open, 100.0); // 前バケット終値で補う
        assert_eq!(buckets[1].high, 110.0);
        assert_eq!(buckets[1].low, 100.0);
        assert_eq!(buckets[1].close, 110.0);
        // Python 実測: moving_average([1,2,3,4,5], 3) = [None,None,2,3,4]。
        assert_eq!(
            moving_average(&[1.0, 2.0, 3.0, 4.0, 5.0], 3),
            vec![None, None, Some(2.0), Some(3.0), Some(4.0)]
        );
    }

    #[test]
    fn convert_moves_from_pool_without_fee() {
        let mut state = MarketState::new("2026-12-04");
        let result = state.apply_convert("u1", 12.345).unwrap();
        assert_eq!(result.tokens, 12.34); // 0.01 単位へ切り捨て
        assert_eq!(result.balance, 12.34);
        assert_eq!(state.burned_aga, 0);
        assert!(state.apply_convert("u1", 0.0).is_err());
    }
}
