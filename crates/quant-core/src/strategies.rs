use crate::cost::PintuCostModel;
use crate::engine::{run_portfolio_backtest, AlignedMarket};
use crate::models::{ActionTicket, BacktestMetrics};
use crate::universe::to_pintu_symbol;
use rayon::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategyKind {
    HaaSimplePintu,
    LethargicAssetAllocation,
    DualGateAbsoluteMomentum,
}

impl StrategyKind {
    pub const ALL: [StrategyKind; 3] = [
        StrategyKind::HaaSimplePintu,
        StrategyKind::LethargicAssetAllocation,
        StrategyKind::DualGateAbsoluteMomentum,
    ];

    pub fn display_name(&self) -> &'static str {
        match self {
            StrategyKind::HaaSimplePintu => "HAA-Simple Pintu (TIPon Canary + 1% Buffer)",
            StrategyKind::LethargicAssetAllocation => "LAA (Lethargic Asset Allocation, Ultra-Low TO)",
            StrategyKind::DualGateAbsoluteMomentum => "Dual-Gate Absolute Momentum (100% 1 ETF)",
        }
    }

    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => StrategyKind::LethargicAssetAllocation,
            2 => StrategyKind::DualGateAbsoluteMomentum,
            _ => StrategyKind::HaaSimplePintu,
        }
    }
}

pub fn run_strategy_matrix(kind: StrategyKind, m: &AlignedMarket) -> Vec<BacktestMetrics> {
    PintuCostModel::REALITY_MATRIX
        .par_iter()
        .map(|&cost| run_single_strategy(kind, m, cost))
        .collect()
}

pub fn run_single_strategy(
    kind: StrategyKind,
    m: &AlignedMarket,
    cost: PintuCostModel,
) -> BacktestMetrics {
    match kind {
        StrategyKind::HaaSimplePintu => {
            let mut was_risk_on = false;
            let buf = 0.01;
            run_portfolio_backtest(
                kind.display_name(),
                m,
                cost,
                move |m, t, _| eval_haa_simple(m, t, buf, &mut was_risk_on),
                260,
                0.03,
            )
        }
        StrategyKind::LethargicAssetAllocation => {
            let mut risk_off = false;
            run_portfolio_backtest(
                kind.display_name(),
                m,
                cost,
                move |m, t, _| eval_laa(m, t, &mut risk_off),
                260,
                0.03,
            )
        }
        StrategyKind::DualGateAbsoluteMomentum => {
            let mut hold_eq = true;
            let buf = 0.015;
            run_portfolio_backtest(
                kind.display_name(),
                m,
                cost,
                move |m, t, _| eval_dual_gate(m, t, buf, &mut hold_eq),
                260,
                0.03,
            )
        }
    }
}

fn eval_haa_simple(m: &AlignedMarket, t: usize, buf: f64, was_risk_on: &mut bool) -> Option<Vec<f64>> {
    if !m.is_month_end(t) {
        return None;
    }
    let i_tip = *m.sym_index.get("TIP")?;
    let i_spy = *m.sym_index.get("SPY")?;
    let i_qqq = *m.sym_index.get("QQQ")?;
    let i_gld = *m.sym_index.get("GLD")?;
    let i_shy = *m.sym_index.get("SHY")?;
    let i_ief = *m.sym_index.get("IEF")?;

    let m_tip = m.momentum_13612(t, i_tip);
    let m_spy = m.momentum_13612(t, i_spy);
    let m_qqq = m.momentum_13612(t, i_qqq);
    let m_gld = m.momentum_13612(t, i_gld);
    let m_shy = m.momentum_13612(t, i_shy);
    let m_ief = m.momentum_13612(t, i_ief);

    let risk_on = if *was_risk_on {
        !(m_tip < -buf || m_spy < -buf)
    } else {
        m_tip > buf && m_spy > buf
    };
    *was_risk_on = risk_on;

    let mut w = vec![0.0; m.n_assets];
    if risk_on {
        w[i_spy] = 0.50;
        if m_qqq >= m_gld && m_qqq > 0.0 {
            w[i_qqq] = 0.50;
        } else if m_gld > 0.0 {
            w[i_gld] = 0.50;
        } else {
            w[i_spy] = 1.00;
        }
    } else if m_ief > m_shy + buf {
        w[i_ief] = 1.00;
    } else {
        w[i_shy] = 1.00;
    }
    Some(w)
}

fn eval_laa(m: &AlignedMarket, t: usize, risk_off: &mut bool) -> Option<Vec<f64>> {
    if !m.is_month_end(t) {
        return None;
    }
    let i_spy = *m.sym_index.get("SPY")?;
    let i_qqq = *m.sym_index.get("QQQ")?;
    let i_gld = *m.sym_index.get("GLD")?;
    let i_ief = *m.sym_index.get("IEF")?;
    let i_shy = *m.sym_index.get("SHY")?;

    let spy_c = m.px(t, i_spy);
    let spy_sma200 = m.sma(t, i_spy, 200);
    let trend_down = spy_c < spy_sma200 * 0.98;
    let trend_up = spy_c > spy_sma200;
    let macro_bad = !m.unrate_aligned[t].is_nan()
        && !m.unrate_sma12[t].is_nan()
        && m.unrate_aligned[t] > m.unrate_sma12[t];

    if !*risk_off && trend_down && macro_bad {
        *risk_off = true;
    } else if *risk_off && (trend_up || !macro_bad) {
        *risk_off = false;
    }

    let mut w = vec![0.0; m.n_assets];
    w[i_spy] = 0.25;
    w[i_gld] = 0.25;
    w[i_ief] = 0.25;
    if *risk_off {
        w[i_shy] = 0.25;
    } else {
        w[i_qqq] = 0.25;
    }
    Some(w)
}

fn eval_dual_gate(m: &AlignedMarket, t: usize, buf: f64, hold_eq: &mut bool) -> Option<Vec<f64>> {
    if !m.is_month_end(t) {
        return None;
    }
    let i_spy = *m.sym_index.get("SPY")?;
    let i_shy = *m.sym_index.get("SHY")?;
    let i_ief = *m.sym_index.get("IEF")?;

    let m_spy = m.momentum_3612(t, i_spy);
    let m_shy = m.momentum_3612(t, i_shy);
    let m_ief = m.momentum_3612(t, i_ief);

    if *hold_eq {
        if m_spy < m_shy - buf {
            *hold_eq = false;
        }
    } else if m_spy > m_shy + buf {
        *hold_eq = true;
    }

    let mut w = vec![0.0; m.n_assets];
    if *hold_eq {
        w[i_spy] = 1.00;
    } else if m_ief > m_shy + buf {
        w[i_ief] = 1.00;
    } else {
        w[i_shy] = 1.00;
    }
    Some(w)
}

pub fn generate_live_tickets(
    kind: StrategyKind,
    m: &AlignedMarket,
    max_slippage_bps: f64,
) -> Vec<ActionTicket> {
    let mut latest: Option<Vec<f64>> = None;
    match kind {
        StrategyKind::HaaSimplePintu => {
            let mut st = false;
            for t in 260..m.t_len {
                if let Some(w) = eval_haa_simple(m, t, 0.01, &mut st) {
                    latest = Some(w);
                }
            }
        }
        StrategyKind::LethargicAssetAllocation => {
            let mut st = false;
            for t in 260..m.t_len {
                if let Some(w) = eval_laa(m, t, &mut st) {
                    latest = Some(w);
                }
            }
        }
        StrategyKind::DualGateAbsoluteMomentum => {
            let mut st = true;
            for t in 260..m.t_len {
                if let Some(w) = eval_dual_gate(m, t, 0.015, &mut st) {
                    latest = Some(w);
                }
            }
        }
    }

    let Some(weights) = latest else { return Vec::new() };
    let last_t = m.t_len - 1;
    let mut out = Vec::new();
    for (i, &w) in weights.iter().enumerate() {
        if w <= 0.001 {
            continue;
        }
        let us = &m.symbols[i];
        let pintu = to_pintu_symbol(us);
        let px = m.px(last_t, i);
        let max_limit = px * (1.0 + max_slippage_bps * 1e-4);
        out.push(ActionTicket {
            signal_date: m.dates[last_t],
            strategy_name: kind.display_name().to_string(),
            action: "ALLOCATE".to_string(),
            us_ticker: us.clone(),
            pintu_symbol: pintu,
            target_weight_pct: (w * 1000.0).round() / 10.0,
            reference_price_usd: (px * 100.0).round() / 100.0,
            max_limit_price_usd: (max_limit * 100.0).round() / 100.0,
            rationale: "Pintu Pro Maker Limit (21:35-04:00 WIB)".to_string(),
        });
    }
    out
}
