use crate::cost::PintuCostModel;
use crate::models::{BacktestMetrics, DailyBar, MacroPoint};
use std::collections::{HashMap, VecDeque};

/// Contiguous Structure-of-Arrays (SoA) aligned market tensor [T * N].
pub struct AlignedMarket {
    pub dates: Vec<i32>,
    pub symbols: Vec<String>,
    pub adj_close: Vec<f64>, // flat [t * n_assets + asset_idx]
    pub sym_index: HashMap<String, usize>,
    pub unrate_aligned: Vec<f64>,
    pub unrate_sma12: Vec<f64>,
    pub vix_aligned: Vec<f64>,
    pub t_len: usize,
    pub n_assets: usize,
}

impl AlignedMarket {
    #[inline(always)]
    pub fn px(&self, t: usize, sym_idx: usize) -> f64 {
        self.adj_close[t * self.n_assets + sym_idx]
    }

    pub fn align(
        bars_by_sym: &HashMap<String, Vec<DailyBar>>,
        unrate: &[MacroPoint],
        vix: &[MacroPoint],
        min_date: i32,
    ) -> Result<Self, String> {
        let spy = bars_by_sym
            .get("SPY")
            .ok_or_else(|| "SPY data required as master calendar".to_string())?;
        let dates: Vec<i32> = spy.iter().filter(|b| b.date_int >= min_date).map(|b| b.date_int).collect();
        if dates.len() < 300 {
            return Err(format!("Insufficient SPY bars ({})", dates.len()));
        }

        let mut symbols: Vec<String> = bars_by_sym.keys().cloned().collect();
        symbols.sort();
        let mut sym_index = HashMap::with_capacity(symbols.len());
        for (i, s) in symbols.iter().enumerate() {
            sym_index.insert(s.clone(), i);
        }

        let t_len = dates.len();
        let n_assets = symbols.len();
        let mut adj_close = vec![f64::NAN; t_len * n_assets];

        for (s_idx, sym) in symbols.iter().enumerate() {
            let list = &bars_by_sym[sym];
            let mut p = 0usize;
            let mut last_val = f64::NAN;
            for (t, &d) in dates.iter().enumerate() {
                while p < list.len() && list[p].date_int <= d {
                    last_val = list[p].adj_close;
                    p += 1;
                }
                adj_close[t * n_assets + s_idx] = last_val;
            }
        }

        // Align UNRATE with ~1 month publication lag (causal, zero lookahead)
        let mut unrate_aligned = vec![f64::NAN; t_len];
        let mut unrate_sma12 = vec![f64::NAN; t_len];
        let mut up = 0usize;
        let mut recent: VecDeque<f64> = VecDeque::with_capacity(13);
        let mut last_ym = -1i32;
        let mut cur_unrate = f64::NAN;

        for (t, &d) in dates.iter().enumerate() {
            // Lag by ~1 month (subtract 100 in YYYYMMDD safely)
            let lag_d = subtract_one_month(d);
            while up < unrate.len() && unrate[up].date_int <= lag_d {
                cur_unrate = unrate[up].value;
                let ym = unrate[up].date_int / 100;
                if ym != last_ym {
                    last_ym = ym;
                    recent.push_back(cur_unrate);
                    if recent.len() > 12 {
                        recent.pop_front();
                    }
                }
                up += 1;
            }
            unrate_aligned[t] = cur_unrate;
            if recent.len() >= 12 {
                let sum: f64 = recent.iter().sum();
                unrate_sma12[t] = sum / (recent.len() as f64);
            }
        }

        let mut vix_aligned = vec![18.0; t_len];
        let mut vp = 0usize;
        let mut cur_vix = 18.0;
        for (t, &d) in dates.iter().enumerate() {
            while vp < vix.len() && vix[vp].date_int <= d {
                cur_vix = vix[vp].value;
                vp += 1;
            }
            vix_aligned[t] = cur_vix;
        }

        Ok(Self {
            dates,
            symbols,
            adj_close,
            sym_index,
            unrate_aligned,
            unrate_sma12,
            vix_aligned,
            t_len,
            n_assets,
        })
    }

    #[inline]
    pub fn is_month_end(&self, t: usize) -> bool {
        if t + 1 >= self.t_len {
            return true;
        }
        ((self.dates[t] / 100) % 100) != ((self.dates[t + 1] / 100) % 100)
    }

    #[inline]
    pub fn momentum_13612(&self, t: usize, sym_idx: usize) -> f64 {
        let p0 = self.px(t, sym_idx);
        let p1 = self.px(t - 21, sym_idx);
        let p3 = self.px(t - 63, sym_idx);
        let p6 = self.px(t - 126, sym_idx);
        let p12 = self.px(t - 252, sym_idx);
        if p0.is_nan() || p12.is_nan() || p12 <= 0.0 {
            return f64::NAN;
        }
        0.25 * ((p0 / p1 - 1.0) + (p0 / p3 - 1.0) + (p0 / p6 - 1.0) + (p0 / p12 - 1.0))
    }

    #[inline]
    pub fn momentum_3612(&self, t: usize, sym_idx: usize) -> f64 {
        let p0 = self.px(t, sym_idx);
        let p3 = self.px(t - 63, sym_idx);
        let p6 = self.px(t - 126, sym_idx);
        let p12 = self.px(t - 252, sym_idx);
        if p0.is_nan() || p12.is_nan() || p12 <= 0.0 {
            return f64::NAN;
        }
        ((p0 / p3 - 1.0) + (p0 / p6 - 1.0) + (p0 / p12 - 1.0)) / 3.0
    }

    #[inline]
    pub fn sma(&self, t: usize, sym_idx: usize, period: usize) -> f64 {
        let mut sum = 0.0;
        for k in (t + 1 - period)..=t {
            sum += self.px(k, sym_idx);
        }
        sum / (period as f64)
    }
}

fn subtract_one_month(d: i32) -> i32 {
    let mut y = d / 10000;
    let mut m = (d / 100) % 100;
    let day = (d % 100).min(28);
    if m == 1 {
        y -= 1;
        m = 12;
    } else {
        m -= 1;
    }
    y * 10000 + m * 100 + day
}

/// Zero-allocation portfolio-level replay (Sell-Before-Buy + exact PintuCostModel).
pub fn run_portfolio_backtest<F>(
    strategy_name: &str,
    m: &AlignedMarket,
    cost: PintuCostModel,
    mut policy: F,
    warmup_bars: usize,
    weight_drift_threshold: f64,
) -> BacktestMetrics
where
    F: FnMut(&AlignedMarket, usize, &[f64]) -> Option<Vec<f64>>,
{
    let t_len = m.t_len;
    let n = m.n_assets;
    let eval_len = t_len - warmup_bars;

    let mut equity_curve = vec![0.0; eval_len];
    let mut daily_returns = vec![0.0; eval_len];
    let mut dates = vec![0i32; eval_len];

    let mut cash = 1.0f64;
    let mut units = vec![0.0f64; n];
    let mut cur_w = vec![0.0f64; n];
    let mut total_trades = 0usize;
    let mut total_turnover = 0.0f64;
    let mut total_fees_paid = 0.0f64;
    let mut prev_eq = 1.0f64;

    for t in warmup_bars..t_len {
        let mut eq = cash;
        for i in 0..n {
            if units[i] > 0.0 {
                let px = m.px(t, i);
                if !px.is_nan() && px > 0.0 {
                    eq += units[i] * px;
                }
            }
        }

        let idx = t - warmup_bars;
        dates[idx] = m.dates[t];
        equity_curve[idx] = eq;
        daily_returns[idx] = if idx == 0 { 0.0 } else { eq / prev_eq - 1.0 };
        prev_eq = eq;

        for i in 0..n {
            let px = m.px(t, i);
            cur_w[i] = if units[i] > 0.0 && !px.is_nan() && eq > 0.0 {
                units[i] * px / eq
            } else {
                0.0
            };
        }

        let Some(target) = policy(m, t, &cur_w) else { continue };
        let needs_action = (0..n).any(|i| (target[i] - cur_w[i]).abs() >= weight_drift_threshold);
        if !needs_action {
            continue;
        }

        // 1. SELL-BEFORE-BUY (frees cash after Pintu sell fee + PPh 22 0.21%)
        for i in 0..n {
            let diff_w = target[i] - cur_w[i];
            if diff_w >= -weight_drift_threshold {
                continue;
            }
            let px = m.px(t, i);
            if px.is_nan() || px <= 0.0 {
                continue;
            }
            let mut sell_notional = (units[i] * px).min(-diff_w * eq);
            if target[i] <= 1e-6 {
                sell_notional = units[i] * px;
            }
            if sell_notional <= 1e-9 {
                continue;
            }
            let fee = sell_notional * cost.sell_cost_frac();
            cash += sell_notional - fee;
            units[i] = if target[i] <= 1e-6 {
                0.0
            } else {
                (units[i] - sell_notional / px).max(0.0)
            };
            total_fees_paid += fee / eq;
            total_turnover += (sell_notional / eq) * 0.5;
            total_trades += 1;
        }

        let mut eq_post_sell = cash;
        for i in 0..n {
            let px = m.px(t, i);
            if units[i] > 0.0 && !px.is_nan() {
                eq_post_sell += units[i] * px;
            }
        }

        // 2. BUY using freed cash
        let mut total_buy_needed = 0.0;
        for i in 0..n {
            let px = m.px(t, i);
            if px.is_nan() || px <= 0.0 {
                continue;
            }
            let cur_val = units[i] * px;
            let tgt_val = target[i] * eq_post_sell;
            if tgt_val - cur_val >= weight_drift_threshold * eq_post_sell {
                total_buy_needed += tgt_val - cur_val;
            }
        }

        if total_buy_needed > 1e-9 && cash > 1e-9 {
            let max_spend = cash / (1.0 + cost.buy_cost_frac());
            let scale = (max_spend / total_buy_needed).min(1.0);
            for i in 0..n {
                let px = m.px(t, i);
                if px.is_nan() || px <= 0.0 {
                    continue;
                }
                let cur_val = units[i] * px;
                let tgt_val = target[i] * eq_post_sell;
                let mut buy_notional = (tgt_val - cur_val) * scale;
                if buy_notional < weight_drift_threshold * eq_post_sell * 0.5 {
                    continue;
                }
                let mut fee = buy_notional * cost.buy_cost_frac();
                if buy_notional + fee > cash {
                    buy_notional = cash / (1.0 + cost.buy_cost_frac());
                    fee = buy_notional * cost.buy_cost_frac();
                }
                cash -= buy_notional + fee;
                units[i] += buy_notional / px;
                total_fees_paid += fee / eq_post_sell;
                total_turnover += (buy_notional / eq_post_sell) * 0.5;
                total_trades += 1;
            }
        }
    }

    let years = (eval_len as f64) / 252.0;
    let final_eq = *equity_curve.last().unwrap_or(&1.0);
    let cagr = (final_eq.max(1e-9).powf(1.0 / years) - 1.0) * 100.0;

    let count = (eval_len.saturating_sub(1)).max(1) as f64;
    let mean_r: f64 = daily_returns.iter().skip(1).sum::<f64>() / count;
    let var_r: f64 = daily_returns
        .iter()
        .skip(1)
        .map(|&r| {
            let d = r - mean_r;
            d * d
        })
        .sum::<f64>()
        / (eval_len.saturating_sub(2)).max(1) as f64;
    let std_daily = var_r.sqrt();
    let ann_vol = std_daily * 252.0_f64.sqrt() * 100.0;
    let sharpe = if std_daily > 1e-12 {
        (mean_r / std_daily) * 252.0_f64.sqrt()
    } else {
        0.0
    };

    let mut peak = equity_curve[0];
    let mut max_dd = 0.0f64;
    for &eq in &equity_curve {
        if eq > peak {
            peak = eq;
        }
        let dd = (peak - eq) / peak;
        if dd > max_dd {
            max_dd = dd;
        }
    }
    let max_dd_pct = max_dd * 100.0;
    let calmar = if max_dd_pct > 0.01 { cagr / max_dd_pct } else { 0.0 };

    BacktestMetrics {
        strategy_name: strategy_name.to_string(),
        cost_scenario: cost.name.to_string(),
        round_trip_bps: cost.round_trip_bps(),
        start_date: dates[0],
        end_date: *dates.last().unwrap_or(&0),
        trading_days: eval_len,
        total_trades,
        cagr_pct: (cagr * 100.0).round() / 100.0,
        annual_vol_pct: (ann_vol * 100.0).round() / 100.0,
        sharpe_ratio: (sharpe * 100.0).round() / 100.0,
        max_drawdown_pct: (max_dd_pct * 100.0).round() / 100.0,
        calmar_ratio: (calmar * 100.0).round() / 100.0,
        annual_turnover_pct: ((total_turnover / years) * 1000.0).round() / 10.0,
        total_fees_and_tax_pct: (total_fees_paid * 10000.0).round() / 100.0,
        final_equity: (final_eq * 1000.0).round() / 1000.0,
        daily_returns,
        equity_curve,
        dates,
    }
}
