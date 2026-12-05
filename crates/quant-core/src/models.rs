use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct DailyBar {
    pub date_int: i32, // YYYYMMDD
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub adj_close: f64,
    pub volume: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct MacroPoint {
    pub date_int: i32,
    pub value: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PintuIssuer {
    XStocks24x7,
    Ondo24x5,
}

#[derive(Clone, Copy, Debug)]
pub struct PintuAsset {
    pub us_ticker: &'static str,
    pub pintu_symbol: &'static str,
    pub category: &'static str,
    pub issuer: PintuIssuer,
    pub min_order_idr: i64,
}

#[derive(Clone, Debug)]
pub struct BacktestMetrics {
    pub strategy_name: String,
    pub cost_scenario: String,
    pub round_trip_bps: f64,
    pub start_date: i32,
    pub end_date: i32,
    pub trading_days: usize,
    pub total_trades: usize,
    pub cagr_pct: f64,
    pub annual_vol_pct: f64,
    pub sharpe_ratio: f64,
    pub max_drawdown_pct: f64,
    pub calmar_ratio: f64,
    pub annual_turnover_pct: f64,
    pub total_fees_and_tax_pct: f64,
    pub final_equity: f64,
    pub daily_returns: Vec<f64>,
    pub equity_curve: Vec<f64>,
    pub dates: Vec<i32>,
}

#[derive(Clone, Debug)]
pub struct ValidationSummary {
    pub wfe_ratio: f64,
    pub bootstrap_sharpe_ci_low: f64,
    pub bootstrap_sharpe_ci_high: f64,
    pub deflated_sharpe_prob: f64,
    pub passed_pintu_gate: bool,
    pub gate_reason: String,
}

#[derive(Clone, Debug)]
pub struct ActionTicket {
    pub signal_date: i32,
    pub strategy_name: String,
    pub action: String,
    pub us_ticker: String,
    pub pintu_symbol: String,
    pub target_weight_pct: f64,
    pub reference_price_usd: f64,
    pub max_limit_price_usd: f64,
    pub rationale: String,
}
