use crate::models::{DailyBar, PintuAsset};

#[derive(Clone, Debug)]
pub struct StockScanResult {
    pub pintu_symbol: String,
    pub us_ticker: String,
    pub category: String,
    pub min_order_idr: i64,
    pub last_date: i32,
    pub close: f64,
    pub chg_1d_pct: f64,
    pub mom_20d_pct: f64,
    pub mom_60d_pct: f64,
    pub dd_52w_pct: f64,
    pub sma20: f64,
    pub sma50: f64,
    pub sma200: f64,
    pub rsi14: f64,
    pub atr14: f64,
    pub atr14_pct: f64,
    pub trend_code: i32, // 1 = UPTREND, 0 = SIDEWAYS, -1 = DOWNTREND, 2 = OVERBOUGHT
    pub signal_label: String,
    pub risk_level: String,
    pub suggested_sl_usd: f64,
    pub suggested_tp_usd: f64,
    pub breakeven_taker_usd: f64,
    pub summary_note: String,
}

#[derive(Clone, Debug)]
pub struct RecoveryPlan {
    pub initial_idr: f64,
    pub current_idr: f64,
    pub loss_idr: f64,
    pub loss_pct: f64,
    pub target_idr: f64,
    pub gross_gain_needed_pct: f64,
    pub net_gain_maker_pct: f64,
    pub net_gain_taker_pct: f64,
    pub net_gain_idr_direct_pct: f64,
    pub is_micro_mode: bool,
    pub advice: String,
}

pub fn sma_last(bars: &[DailyBar], period: usize) -> f64 {
    if bars.is_empty() {
        return 0.0;
    }
    let n = bars.len().min(period);
    let slice = &bars[bars.len() - n..];
    slice.iter().map(|b| b.close).sum::<f64>() / (n as f64)
}

pub fn rsi_14(bars: &[DailyBar]) -> f64 {
    if bars.len() < 15 {
        return 50.0;
    }
    let start = bars.len() - 15;
    let mut gains = 0.0;
    let mut losses = 0.0;
    for i in (start + 1)..bars.len() {
        let diff = bars[i].close - bars[i - 1].close;
        if diff > 0.0 {
            gains += diff;
        } else {
            losses += -diff;
        }
    }
    let avg_gain = gains / 14.0;
    let avg_loss = losses / 14.0;
    if avg_loss <= 1e-12 {
        return 100.0;
    }
    let rs = avg_gain / avg_loss;
    100.0 - (100.0 / (1.0 + rs))
}

pub fn atr_14(bars: &[DailyBar]) -> f64 {
    if bars.len() < 15 {
        return 0.0;
    }
    let start = bars.len() - 14;
    let mut sum_tr = 0.0;
    for i in start..bars.len() {
        let h = bars[i].high;
        let l = bars[i].low;
        let prev_c = bars[i - 1].close;
        let tr = (h - l).max((h - prev_c).abs()).max((l - prev_c).abs());
        sum_tr += tr;
    }
    sum_tr / 14.0
}

pub fn analyze_stock(asset: &PintuAsset, bars: &[DailyBar]) -> Option<StockScanResult> {
    if bars.len() < 25 {
        return None;
    }
    let last = bars[bars.len() - 1];
    let prev = bars[bars.len() - 2];
    let close = last.close;
    let chg_1d_pct = if prev.close > 0.0 {
        ((close / prev.close) - 1.0) * 100.0
    } else {
        0.0
    };

    let idx_20 = bars.len().saturating_sub(21);
    let mom_20d_pct = if bars[idx_20].close > 0.0 {
        ((close / bars[idx_20].close) - 1.0) * 100.0
    } else {
        0.0
    };

    let idx_60 = bars.len().saturating_sub(61);
    let mom_60d_pct = if bars[idx_60].close > 0.0 {
        ((close / bars[idx_60].close) - 1.0) * 100.0
    } else {
        0.0
    };

    let lookback_52w = bars.len().min(252);
    let high_52w = bars[bars.len() - lookback_52w..]
        .iter()
        .map(|b| b.high)
        .fold(0.0_f64, f64::max);
    let dd_52w_pct = if high_52w > 0.0 {
        ((close / high_52w) - 1.0) * 100.0
    } else {
        0.0
    };

    let sma20 = sma_last(bars, 20);
    let sma50 = sma_last(bars, 50);
    let sma200 = sma_last(bars, 200);
    let rsi14 = rsi_14(bars);
    let atr14 = atr_14(bars);
    let atr14_pct = if close > 0.0 { (atr14 / close) * 100.0 } else { 0.0 };

    let is_etf = asset.category.starts_with("ETF");
    let (trend_code, signal_label, summary_note) = if close > sma50 && sma50 > sma200 && rsi14 < 74.0 {
        (
            1,
            "UPTREND (Layak Pantau)".to_string(),
            format!(
                "Harga di atas SMA50 (${:.2}) & SMA200 (${:.2}). Tren utama sehat untuk akumulasi bertahap pakai Limit Maker.",
                sma50, sma200
            ),
        )
    } else if close > sma50 && rsi14 >= 74.0 {
        (
            2,
            "OVERBOUGHT (Tunggu Pullback)".to_string(),
            format!(
                "RSI {:.1} sudah jenuh beli. Hindari FOMO di pucuk; tunggu koreksi sehat mendekati SMA20 (${:.2}).",
                rsi14, sma20
            ),
        )
    } else if close < sma50 && close < sma200 {
        (
            -1,
            "DOWNTREND (Jangan Serok)".to_string(),
            format!(
                "Harga di bawah SMA50 (${:.2}) & SMA200 (${:.2}), turun {:.1}% dari puncak 52 minggu. Rawan pisau jatuh — tunggu harga kembali di atas SMA50.",
                sma50, sma200, dd_52w_pct.abs()
            ),
        )
    } else {
        (
            0,
            "SIDEWAYS / KONSOLIDASI".to_string(),
            format!(
                "Tren belum solid (di antara SMA50 ${:.2} dan SMA200 ${:.2}). Jangan overtrading biar tidak tergerus fee Pintu.",
                sma50, sma200
            ),
        )
    };

    let risk_level = if is_etf {
        "RENDAH (ETF Indeks)".to_string()
    } else if atr14_pct >= 3.2 || dd_52w_pct <= -20.0 {
        "TINGGI (Saham Tunggal)".to_string()
    } else {
        "SEDANG (Saham Tunggal)".to_string()
    };

    let suggested_sl_usd = (close - 2.0 * atr14).max(0.01);
    let suggested_tp_usd = close + 3.0 * atr14;
    let breakeven_taker_usd = close * 1.00801;

    Some(StockScanResult {
        pintu_symbol: asset.pintu_symbol.to_string(),
        us_ticker: asset.us_ticker.to_string(),
        category: asset.category.to_string(),
        min_order_idr: asset.min_order_idr,
        last_date: last.date_int,
        close,
        chg_1d_pct,
        mom_20d_pct,
        mom_60d_pct,
        dd_52w_pct,
        sma20,
        sma50,
        sma200,
        rsi14,
        atr14,
        atr14_pct,
        trend_code,
        signal_label,
        risk_level,
        suggested_sl_usd,
        suggested_tp_usd,
        breakeven_taker_usd,
        summary_note,
    })
}

pub fn compute_recovery_plan(initial_idr: f64, current_idr: f64, target_profit_pct: f64) -> RecoveryPlan {
    let init = initial_idr.max(1.0);
    let curr = current_idr.max(1.0);
    let loss_idr = curr - init;
    let loss_pct = ((curr / init) - 1.0) * 100.0;
    let target_idr = init * (1.0 + target_profit_pct / 100.0);
    let gross_mult = target_idr / curr;
    let gross_gain_needed_pct = (gross_mult - 1.0) * 100.0;

    let net_gain_maker_pct = ((gross_mult / (1.0 - 0.005611)) - 1.0) * 100.0;
    let net_gain_taker_pct = ((gross_mult / (1.0 - 0.008011)) - 1.0) * 100.0;
    let net_gain_idr_direct_pct = ((gross_mult / (1.0 - 0.014611)) - 1.0) * 100.0;

    let is_micro_mode = curr < 250_000.0;
    let advice = if is_micro_mode {
        "MODE MODAL MIKRO (< Rp 250.000): Fokus ke xStocks min Rp 11.000 (SPYX / QQQX). Hindari Ondo (min Rp 100.000) & hindari scalping harian supaya saldo tidak habis kena fee."
            .to_string()
    } else if loss_pct < -20.0 {
        "Drawdown > 20%: Hindari revenge-trading atau all-in 1 saham tunggal. Prioritaskan aset Uptrend / ETF indeks dan eksekusi Limit Maker di jam market AS (21:35-04:00 WIB)."
            .to_string()
    } else {
        "Modal cukup untuk diversifikasi ETF + xStocks. Selalu gunakan Limit Maker (0,12%) di Pintu Pro Spot."
            .to_string()
    };

    RecoveryPlan {
        initial_idr: init,
        current_idr: curr,
        loss_idr,
        loss_pct,
        target_idr,
        gross_gain_needed_pct,
        net_gain_maker_pct,
        net_gain_taker_pct,
        net_gain_idr_direct_pct,
        is_micro_mode,
        advice,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::XSTOCKS_SCANNER_ASSETS;

    #[test]
    fn recovery_from_60k_to_100k_needs_over_66_pct() {
        let p = compute_recovery_plan(100_000.0, 60_000.0, 0.0);
        assert!(p.is_micro_mode);
        assert!((p.loss_pct - (-40.0)).abs() < 0.01);
        assert!(p.gross_gain_needed_pct > 66.6);
        assert!(p.net_gain_taker_pct > p.gross_gain_needed_pct);
    }

    #[test]
    fn scanner_detects_uptrend_and_downtrend() {
        let mut up_bars = Vec::new();
        for i in 0..220 {
            let px = 100.0 + (i as f64) * 0.5;
            up_bars.push(DailyBar {
                date_int: 20250101 + i,
                open: px - 0.2,
                high: px + 0.5,
                low: px - 0.5,
                close: px,
                adj_close: px,
                volume: 1_000_000,
            });
        }
        let res = analyze_stock(&XSTOCKS_SCANNER_ASSETS[0], &up_bars).unwrap();
        assert!(res.trend_code == 1 || res.trend_code == 2);

        let mut down_bars = Vec::new();
        for i in 0..220 {
            let px = 220.0 - (i as f64) * 0.4;
            down_bars.push(DailyBar {
                date_int: 20250101 + i,
                open: px + 0.2,
                high: px + 0.5,
                low: px - 0.5,
                close: px,
                adj_close: px,
                volume: 1_000_000,
            });
        }
        let res_down = analyze_stock(&XSTOCKS_SCANNER_ASSETS[2], &down_bars).unwrap();
        assert_eq!(res_down.trend_code, -1);
    }
}
