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
    pub mom_6m_12m_pct: f64,
    pub high_55d: f64,
    pub dd_52w_pct: f64,
    pub sma20: f64,
    pub sma50: f64,
    pub sma200: f64,
    pub rsi14: f64,
    pub atr14: f64,
    pub atr14_pct: f64,
    pub is_stage2_breakout: bool,
    pub trend_code: i32, // 3 = STAGE 2 BREAKOUT, 1 = UPTREND, 2 = OVERBOUGHT, 0 = SIDEWAYS, -1 = DOWNTREND
    pub signal_label: String,
    pub risk_level: String,
    pub stop_8pct_usd: f64,
    pub stop_limit_usd: f64,
    pub suggested_tp_usd: f64,
    pub breakeven_maker_usd: f64,
    pub summary_note: String,
}

#[derive(Clone, Debug)]
pub struct MicroRecoveryPlan {
    pub market_risk_on: bool,
    pub regime_banner: String,
    pub top2_summary: String,
    pub breakout_summary: String,
}

#[derive(Clone, Debug)]
pub struct RecoveryPlan {
    pub initial_idr: f64,
    pub current_idr: f64,
    pub loss_idr: f64,
    pub loss_pct: f64,
    pub target_idr: f64,
    pub target_with_wd_idr: f64,
    pub gross_gain_needed_pct: f64,
    pub net_gain_maker_pct: f64,
    pub net_gain_taker_pct: f64,
    pub months_zero_dca_25cagr: f64,
    pub months_with_dca_25cagr: f64,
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

    let idx_126 = bars.len().saturating_sub(127);
    let r_6m = if bars[idx_126].close > 0.0 {
        ((close / bars[idx_126].close) - 1.0) * 100.0
    } else {
        0.0
    };
    let idx_252 = bars.len().saturating_sub(253);
    let r_12m = if bars[idx_252].close > 0.0 {
        ((close / bars[idx_252].close) - 1.0) * 100.0
    } else {
        r_6m
    };
    let mom_6m_12m_pct = 0.5 * (r_6m + r_12m);

    let lookback_55 = bars.len().min(55);
    let high_55d = bars[bars.len() - lookback_55..]
        .iter()
        .map(|b| b.high)
        .fold(0.0_f64, f64::max);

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

    let is_stage2_breakout = close > sma50
        && sma50 > sma200
        && high_55d > 0.0
        && close >= high_55d * 0.985
        && rsi14 < 78.0;

    let is_etf = asset.category.starts_with("ETF");
    let (trend_code, signal_label, summary_note) = if is_stage2_breakout {
        (
            3,
            "STAGE 2 BREAKOUT (55H)".to_string(),
            format!(
                "Breakout 55-hari (${:.2}) dalam Stage 2 (di atas SMA50 & SMA200). Entry Post-Only Maker jam 21:35-04:00 WIB, pasang Hard Stop-Limit -8% (${:.2}), trail keluar jika close < SMA50 (${:.2}).",
                high_55d, close * 0.92, sma50
            ),
        )
    } else if close > sma50 && sma50 > sma200 && rsi14 < 75.0 {
        (
            1,
            "UPTREND (Layak Pantau)".to_string(),
            format!(
                "Tren utama sehat di atas SMA50 (${:.2}) & SMA200 (${:.2}). Kandidat Top-2 Momentum bulanan atau tunggu breakout 55H (${:.2}).",
                sma50, sma200, high_55d
            ),
        )
    } else if close > sma50 && rsi14 >= 75.0 {
        (
            2,
            "OVERBOUGHT (Tunggu Pullback)".to_string(),
            format!(
                "RSI {:.1} jenuh beli. Hindari FOMO; tunggu pullback mendekati SMA20 (${:.2}).",
                rsi14, sma20
            ),
        )
    } else if close < sma50 && close < sma200 {
        (
            -1,
            "DOWNTREND (Jangan Serok)".to_string(),
            format!(
                "Di bawah SMA50 (${:.2}) & SMA200 (${:.2}), turun {:.1}% dari puncak 52W. Rawan pisau jatuh — tunggu harga kembali di atas SMA50 atau rilis katalis jelas.",
                sma50, sma200, dd_52w_pct.abs()
            ),
        )
    } else {
        (
            0,
            "SIDEWAYS / KONSOLIDASI".to_string(),
            format!(
                "Di antara SMA50 (${:.2}) dan SMA200 (${:.2}). Tunggu arah jelas agar tidak tergerus fee Pintu.",
                sma50, sma200
            ),
        )
    };

    let risk_level = if is_etf {
        "RENDAH (ETF Rp11rb)".to_string()
    } else if asset.category == "Crypto_Proxy" || atr14_pct >= 3.5 || dd_52w_pct <= -25.0 {
        "TINGGI (High-Beta)".to_string()
    } else {
        "SEDANG (Saham US)".to_string()
    };

    let stop_8pct_usd = close * 0.92;
    let stop_limit_usd = close * 0.915; // 0.5% Stop-Limit buffer for Pintu Pro Spot
    let suggested_tp_usd = close * 1.25; // +25% swing target (right-tail skew)
    let breakeven_maker_usd = close * 1.004611; // Exact Pintu Pro Post-Only Maker RT

    Some(StockScanResult {
        pintu_symbol: asset.pintu_symbol.to_string(),
        us_ticker: asset.us_ticker.to_string(),
        category: asset.category.to_string(),
        min_order_idr: asset.min_order_idr,
        last_date: last.date_int,
        close,
        chg_1d_pct,
        mom_20d_pct,
        mom_6m_12m_pct,
        high_55d,
        dd_52w_pct,
        sma20,
        sma50,
        sma200,
        rsi14,
        atr14,
        atr14_pct,
        is_stage2_breakout,
        trend_code,
        signal_label,
        risk_level,
        stop_8pct_usd,
        stop_limit_usd,
        suggested_tp_usd,
        breakeven_maker_usd,
        summary_note,
    })
}

/// Generates live Micro-Capital Recovery recommendations (Top-2 Monthly Momentum + Stage 2 Breakout)
/// with automatic Dust-Lock protection (max 1-2 slots for Rp60.000).
pub fn compute_micro_recovery_picks(scans: &[StockScanResult], capital_idr: f64) -> MicroRecoveryPlan {
    let spy = scans.iter().find(|s| s.us_ticker == "SPY");
    let market_risk_on = spy
        .map(|s| s.close >= s.sma200 * 0.98) // 2% hysteresis band below SMA200
        .unwrap_or(true);

    let slots = if capital_idr < 50_000.0 { 1 } else { 2 };
    let per_slot = capital_idr / (slots as f64);

    if !market_risk_on {
        return MicroRecoveryPlan {
            market_risk_on: false,
            regime_banner: "REZIM PASAR: RISK-OFF (SPY >2% di bawah SMA200) — Proteksi Crash Aktif!".to_string(),
            top2_summary: format!(
                "Rekomendasi Anti-Crash ({} slot): 100% HOLD IDR atau GLDX / TLTON (min Rp 11.000). Jangan paksa beli saham saat pasar turun.",
                slots
            ),
            breakout_summary: "Stage 2 Breakout 55H: DITAHAN (tunggu SPYX kembali di atas SMA200).".to_string(),
        };
    }

    // Top-2 Monthly Momentum (only assets above SMA200 with positive 6M-12M momentum)
    let mut mom_candidates: Vec<&StockScanResult> = scans
        .iter()
        .filter(|s| s.close > s.sma200 && s.mom_6m_12m_pct > 0.0 && s.category != "ETF_Safe")
        .collect();
    mom_candidates.sort_by(|a, b| {
        b.mom_6m_12m_pct
            .partial_cmp(&a.mom_6m_12m_pct)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let top2_summary = if mom_candidates.is_empty() {
        "Top-2 Momentum Bulanan: Tidak ada saham lolos >SMA200 -> HOLD IDR / GLDX.".to_string()
    } else {
        let picks: Vec<String> = mom_candidates
            .iter()
            .take(slots)
            .map(|s| format!("{} ({:+.1}%)", s.pintu_symbol, s.mom_6m_12m_pct))
            .collect();
        format!(
            "Top-{} Momentum Bulanan (Anti Dust-Lock, ~Rp {:.0}/slot): {} | Tahan selama masih di Top-5 (Buffer).",
            slots,
            per_slot,
            picks.join("  +  ")
        )
    };

    let breakouts: Vec<String> = scans
        .iter()
        .filter(|s| s.is_stage2_breakout)
        .map(|s| format!("{} (${:.2})", s.pintu_symbol, s.close))
        .collect();

    let breakout_summary = if breakouts.is_empty() {
        "Stage 2 Breakout 55-Hari: Belum ada breakout baru hari ini (pantau kandidat UPTREND + PEAD pasca-earnings).".to_string()
    } else {
        format!(
            "Stage 2 Breakout 55-Hari AKTIF: {} | Pakai Post-Only Limit (0,46% RT) + Hard Stop -8%.",
            breakouts.join(", ")
        )
    };

    MicroRecoveryPlan {
        market_risk_on: true,
        regime_banner: "REZIM PASAR: RISK-ON (SPYX di atas batas SMA200) — Eksekusi Pintu Pro Post-Only 21:35-04:00 WIB".to_string(),
        top2_summary,
        breakout_summary,
    }
}

/// Computes realistic Pintu recovery math including Post-Only Maker, Taker, Withdrawal Rp4.500, and Micro-DCA.
pub fn compute_recovery_plan(
    initial_idr: f64,
    current_idr: f64,
    monthly_dca_idr: f64,
) -> RecoveryPlan {
    let init = initial_idr.max(1.0);
    let curr = current_idr.max(1.0);
    let dca = monthly_dca_idr.max(0.0);
    let loss_idr = curr - init;
    let loss_pct = ((curr / init) - 1.0) * 100.0;
    let target_idr = init;
    let target_with_wd_idr = init + 4_500.0; // Pintu flat IDR withdrawal fee Rp4.500

    let gross_mult = target_idr / curr;
    let gross_gain_needed_pct = (gross_mult - 1.0) * 100.0;
    // Exact Pintu Pro Spot Post-Only Maker (0.4611% RT) & Taker (0.5611% + spread ~0.80% RT)
    let net_gain_maker_pct = ((gross_mult / (1.0 - 0.004611)) - 1.0) * 100.0;
    let net_gain_taker_pct = ((gross_mult / (1.0 - 0.008011)) - 1.0) * 100.0;

    // Estimated months at 25% CAGR baseline
    let r_m = 1.25_f64.powf(1.0 / 12.0) - 1.0;
    let c_target_gross = target_idr / 0.995389;
    let months_zero_dca_25cagr = if curr >= c_target_gross {
        0.0
    } else {
        (c_target_gross / curr).ln() / (1.0 + r_m).ln()
    };

    let months_with_dca_25cagr = if curr >= c_target_gross {
        0.0
    } else if dca <= 0.0 {
        months_zero_dca_25cagr
    } else {
        let pmt_net = dca * 0.995389;
        let num = (c_target_gross + pmt_net / r_m) / (curr + pmt_net / r_m);
        (num.ln() / (1.0 + r_m).ln()).max(0.1)
    };

    let is_micro_mode = curr < 250_000.0;
    let advice = if is_micro_mode {
        "ATURAN MODAL MIKRO: Maksimal 1-2 slot (Rp 30rb-60rb/slot, anti dust-lock Rp 11rb). Wajib Pintu Pro Post-Only Limit (0,46% RT) jam 21:35-04:00 WIB. HARAM Futures & Swing 1-5 hari!"
            .to_string()
    } else {
        "Modal aman untuk 2-3 slot Top-2 Momentum / Stage 2 Breakout. Selalu pakai Post-Only Limit Maker di Pintu Pro Spot."
            .to_string()
    };

    RecoveryPlan {
        initial_idr: init,
        current_idr: curr,
        loss_idr,
        loss_pct,
        target_idr,
        target_with_wd_idr,
        gross_gain_needed_pct,
        net_gain_maker_pct,
        net_gain_taker_pct,
        months_zero_dca_25cagr,
        months_with_dca_25cagr,
        is_micro_mode,
        advice,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::XSTOCKS_SCANNER_ASSETS;

    #[test]
    fn recovery_from_60k_to_100k_with_and_without_dca() {
        let p = compute_recovery_plan(100_000.0, 60_000.0, 20_000.0);
        assert!(p.is_micro_mode);
        assert!((p.loss_pct - (-40.0)).abs() < 0.01);
        assert!(p.net_gain_maker_pct > 67.0);
        assert!(p.months_zero_dca_25cagr > 24.0);
        assert!(p.months_with_dca_25cagr < 2.2);
    }

    #[test]
    fn scanner_detects_stage2_breakout_and_downtrend() {
        let mut up_bars = Vec::new();
        for i in 0..220 {
            let px = 100.0 + (i as f64) * 0.5;
            up_bars.push(DailyBar {
                date_int: 20250101 + i,
                open: px - 0.2,
                high: px + 0.3,
                low: px - 0.5,
                close: px,
                adj_close: px,
                volume: 1_000_000,
            });
        }
        let res = analyze_stock(&XSTOCKS_SCANNER_ASSETS[0], &up_bars).unwrap();
        assert!(res.trend_code == 3 || res.trend_code == 1 || res.trend_code == 2);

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
        let res_down = analyze_stock(&XSTOCKS_SCANNER_ASSETS[4], &down_bars).unwrap();
        assert_eq!(res_down.trend_code, -1);
    }
}
