#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod chart;

use quant_core::engine::AlignedMarket;
use quant_core::models::DailyBar;
use quant_core::scanner::{
    analyze_stock, compute_micro_recovery_picks, compute_recovery_plan, StockScanResult,
};
use quant_core::store::SqliteMarketStore;
use quant_core::strategies::{generate_live_tickets, run_strategy_matrix, StrategyKind};
use quant_core::sync::sync_all;
use quant_core::universe::{find_asset_by_pintu, ALL_SYNC_ASSETS, TAA_CORE_ASSETS, XSTOCKS_SCANNER_ASSETS};
use quant_core::validation::validate_pintu_gate;
use slint::{ModelRc, VecModel};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Instant;

slint::include_modules!();

struct AppCache {
    market: Option<Arc<AlignedMarket>>,
    bars_by_ticker: HashMap<String, Vec<DailyBar>>,
    scans: Vec<StockScanResult>,
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;
    let cache: Arc<Mutex<AppCache>> = Arc::new(Mutex::new(AppCache {
        market: None,
        bars_by_ticker: HashMap::new(),
        scans: Vec::new(),
    }));

    update_recovery_ui(&ui, "100000", "60000", "20000");

    {
        let ui_weak = ui.as_weak();
        let cache_clone = Arc::clone(&cache);
        std::thread::spawn(move || {
            let db_path = resolve_db_path();
            if db_path.exists() {
                if let Ok((m, bars_map, scans)) = load_all_from_db(&db_path) {
                    let m_arc = Arc::new(m);
                    {
                        let mut guard = cache_clone.lock().unwrap();
                        guard.market = Some(Arc::clone(&m_arc));
                        guard.bars_by_ticker = bars_map;
                        guard.scans = scans;
                    }
                    push_scanner_and_chart(ui_weak.clone(), Arc::clone(&cache_clone), 0, 60_000.0);
                    run_eval_and_update(
                        ui_weak,
                        m_arc,
                        0,
                        60_000.0,
                        "Cache offline siap. Klik 'Sync Semua' untuk update 15 aset Rp11rb.".to_string(),
                    );
                }
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let cache_clone = Arc::clone(&cache);
        ui.on_sync_and_run(move || {
            let Some(u) = ui_weak.upgrade() else { return };
            let strat_idx = u.get_selected_strategy();
            let stock_idx = u.get_selected_stock_idx();
            let cap = parse_idr(&u.get_capital_idr(), 60_000.0);
            u.set_is_busy(true);
            u.set_status_text("Syncing 19 aset Pintu (15 Rp11rb + ETF TAA)...".into());

            let w = ui_weak.clone();
            let cache_bg = Arc::clone(&cache_clone);
            std::thread::spawn(move || {
                let db_path = resolve_db_path();
                let res = (|| -> Result<(Arc<AlignedMarket>, HashMap<String, Vec<DailyBar>>, Vec<StockScanResult>, String), String> {
                    let mut store = SqliteMarketStore::open(&db_path).map_err(|e| e.to_string())?;
                    let (ok, bars, ms) = sync_all(&mut store, ALL_SYNC_ASSETS, false);
                    let (m, bars_map, scans) = load_all_from_db(&db_path)?;
                    Ok((
                        Arc::new(m),
                        bars_map,
                        scans,
                        format!("Synced {ok}/{} aset ({bars} bar) dalam {ms} ms", ALL_SYNC_ASSETS.len()),
                    ))
                })();

                match res {
                    Ok((m_arc, bars_map, scans, msg)) => {
                        {
                            let mut guard = cache_bg.lock().unwrap();
                            guard.market = Some(Arc::clone(&m_arc));
                            guard.bars_by_ticker = bars_map;
                            guard.scans = scans;
                        }
                        push_scanner_and_chart(w.clone(), Arc::clone(&cache_bg), stock_idx, cap);
                        run_eval_and_update(w, m_arc, strat_idx, cap, msg);
                    }
                    Err(err) => {
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(u) = w.upgrade() {
                                u.set_is_busy(false);
                                u.set_status_text(format!("Error: {err}").into());
                            }
                        });
                    }
                }
            });
        });
    }

    {
        let ui_weak = ui.as_weak();
        let cache_clone = Arc::clone(&cache);
        ui.on_select_stock(move |idx| {
            let cap = ui_weak
                .upgrade()
                .map(|u| parse_idr(&u.get_capital_idr(), 60_000.0))
                .unwrap_or(60_000.0);
            push_scanner_and_chart(ui_weak.clone(), Arc::clone(&cache_clone), idx, cap);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let cache_clone = Arc::clone(&cache);
        ui.on_recovery_changed(move |init_s, curr_s, dca_s| {
            if let Some(u) = ui_weak.upgrade() {
                update_recovery_ui(&u, &init_s, &curr_s, &dca_s);
                let cap = parse_idr(&curr_s, 60_000.0);
                let idx = u.get_selected_stock_idx();
                push_scanner_and_chart(ui_weak.clone(), Arc::clone(&cache_clone), idx, cap);
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let cache_clone = Arc::clone(&cache);
        ui.on_strategy_changed(move |idx| {
            let Some(u) = ui_weak.upgrade() else { return };
            let cap = parse_idr(&u.get_capital_idr(), 60_000.0);
            let m_opt = cache_clone.lock().unwrap().market.clone();
            if let Some(m_arc) = m_opt {
                let w = ui_weak.clone();
                std::thread::spawn(move || {
                    run_eval_and_update(w, m_arc, idx, cap, "Evaluasi ulang 100% offline.".to_string());
                });
            }
        });
    }

    {
        let ui_weak = ui.as_weak();
        let cache_clone = Arc::clone(&cache);
        ui.on_capital_changed(move |cap_str| {
            let Some(u) = ui_weak.upgrade() else { return };
            let idx = u.get_selected_strategy();
            let cap = parse_idr(&cap_str, 60_000.0);
            let m_opt = cache_clone.lock().unwrap().market.clone();
            if let Some(m_arc) = m_opt {
                let (banner, rows) = build_ticket_rows(StrategyKind::from_index(idx), &m_arc, cap);
                u.set_micro_mode_banner(banner.into());
                u.set_ticket_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
            }
        });
    }

    ui.run()
}

fn update_recovery_ui(u: &AppWindow, init_s: &str, curr_s: &str, dca_s: &str) {
    let init = parse_idr(init_s, 100_000.0);
    let curr = parse_idr(curr_s, 60_000.0);
    let dca = parse_idr(dca_s, 0.0);
    let plan = compute_recovery_plan(init, curr, dca);

    let sign = if plan.loss_idr >= 0.0 { "+" } else { "-" };
    let loss_str = format!(
        "Posisi: {}{} ({:+.1}%)  |  Target Balik Modal: {}  (Cair bersih ke Bank +WD Rp4.500: {})",
        sign,
        format_idr(plan.loss_idr.abs()),
        plan.loss_pct,
        format_idr(plan.target_idr),
        format_idr(plan.target_with_wd_idr)
    );
    let gain_str = format!(
        "Kenaikan Dibutuhkan: {:+.1}% (Murni)  |  {:+.1}% (Post-Only Maker 0,46% RT)  |  {:+.1}% (Taker 0,80% RT)",
        plan.gross_gain_needed_pct,
        plan.net_gain_maker_pct,
        plan.net_gain_taker_pct
    );
    let time_str = format!(
        "Estimasi @25% CAGR: Tanpa Top-Up = {:.1} bulan ({:.1} thn)  |  Dengan Micro-DCA {}/bln = {:.1} bulan!",
        plan.months_zero_dca_25cagr,
        plan.months_zero_dca_25cagr / 12.0,
        format_idr(dca),
        plan.months_with_dca_25cagr
    );

    u.set_rec_loss_summary(loss_str.into());
    u.set_rec_gain_summary(gain_str.into());
    u.set_rec_time_summary(time_str.into());
    u.set_rec_advice(plan.advice.into());
}

fn push_scanner_and_chart(
    ui_weak: slint::Weak<AppWindow>,
    cache: Arc<Mutex<AppCache>>,
    stock_idx: i32,
    capital_idr: f64,
) {
    let (scan_rows, selected_scan, selected_bars, micro_plan) = {
        let guard = cache.lock().unwrap();
        let rows: Vec<ScanRow> = guard
            .scans
            .iter()
            .map(|s| ScanRow {
                pintu_symbol: s.pintu_symbol.clone().into(),
                us_ticker: s.us_ticker.clone().into(),
                price_usd: format!("${:.2}", s.close).into(),
                chg_1d: format!("{:+.2}%", s.chg_1d_pct).into(),
                mom_6m12m: format!("{:+.1}%", s.mom_6m_12m_pct).into(),
                dd_52w: format!("{:.1}%", s.dd_52w_pct).into(),
                rsi14: format!("{:.1}", s.rsi14).into(),
                signal_label: s.signal_label.clone().into(),
                risk_level: s.risk_level.clone().into(),
                trend_code: s.trend_code,
            })
            .collect();

        let micro_plan = compute_micro_recovery_picks(&guard.scans, capital_idr);
        let idx = (stock_idx.max(0) as usize).min(guard.scans.len().saturating_sub(1));
        let sel = guard.scans.get(idx).cloned();
        let bars = sel
            .as_ref()
            .and_then(|s| guard.bars_by_ticker.get(&s.us_ticker).cloned())
            .unwrap_or_default();
        (rows, sel, bars, micro_plan)
    };

    let _ = slint::invoke_from_event_loop(move || {
        if let Some(u) = ui_weak.upgrade() {
            u.set_market_risk_on(micro_plan.market_risk_on);
            u.set_regime_banner(micro_plan.regime_banner.into());
            u.set_top2_banner(micro_plan.top2_summary.into());
            u.set_breakout_banner(micro_plan.breakout_summary.into());
            u.set_scan_rows(ModelRc::from(Rc::new(VecModel::from(scan_rows))));

            if let Some(s) = selected_scan {
                let img = chart::render_candlestick_chart(&selected_bars);
                u.set_chart_image(img);
                u.set_detail_title(format!("{} ({}) — Data {}", s.pintu_symbol, s.us_ticker, s.last_date).into());
                u.set_detail_price(format!("${:.2} ({:+.2}%)", s.close, s.chg_1d_pct).into());
                u.set_detail_signal(s.signal_label.into());
                u.set_detail_trend_code(s.trend_code);
                u.set_detail_risk(format!("Risiko: {} | Min Beli: Rp 11.000", s.risk_level).into());
                u.set_detail_smas(
                    format!(
                        "SMA20: ${:.2}  |  SMA50 (Trail Exit): ${:.2}  |  SMA200: ${:.2}",
                        s.sma20, s.sma50, s.sma200
                    )
                    .into(),
                );
                u.set_detail_indicators(
                    format!(
                        "RSI(14): {:.1}  |  Mom 6-12B: {:+.1}%  |  55H High: ${:.2}  |  DD 52W: {:.1}%",
                        s.rsi14, s.mom_6m_12m_pct, s.high_55d, s.dd_52w_pct
                    )
                    .into(),
                );
                u.set_detail_plan(
                    format!(
                        "BE Post-Only Maker (+0,46%): ${:.2}  |  Hard Stop -8%: ${:.2} (Limit ${:.2})  |  Target +25%: ${:.2}",
                        s.breakeven_maker_usd, s.stop_8pct_usd, s.stop_limit_usd, s.suggested_tp_usd
                    )
                    .into(),
                );
                u.set_detail_note(s.summary_note.into());
            }
        }
    });
}

fn build_ticket_rows(kind: StrategyKind, market: &AlignedMarket, capital_idr: f64) -> (String, Vec<TicketRow>) {
    let tickets = generate_live_tickets(kind, market, 15.0);
    let is_micro = capital_idr < 250_000.0;
    let banner = if is_micro {
        "MODE MODAL MIKRO (< Rp 250.000): Hanya aset min Rp 11.000 (SPYX, QQQX, GLDX, TLTON). Aset min Rp 100.000 otomatis jadi HOLD IDR.".to_string()
    } else {
        String::new()
    };

    let rows = tickets
        .into_iter()
        .map(|tk| {
            let alloc = capital_idr * (tk.target_weight_pct / 100.0);
            let min_order = find_asset_by_pintu(&tk.pintu_symbol)
                .map(|a| a.min_order_idr)
                .unwrap_or(100_000);

            if is_micro && min_order > 11_000 {
                TicketRow {
                    pintu_symbol: "HOLD IDR (Cash)".into(),
                    us_ticker: format!("(ganti {})", tk.pintu_symbol).into(),
                    weight: format!("{:.1}%", tk.target_weight_pct).into(),
                    idr_amount: format_idr(alloc).into(),
                    ref_usd: "-".into(),
                    max_limit_usd: "Min 100rb".into(),
                    note: "Disimpan di IDR karena saldo di bawah min order aset ini".into(),
                }
            } else {
                TicketRow {
                    pintu_symbol: tk.pintu_symbol.into(),
                    us_ticker: tk.us_ticker.into(),
                    weight: format!("{:.1}%", tk.target_weight_pct).into(),
                    idr_amount: format_idr(alloc).into(),
                    ref_usd: format!("${:.2}", tk.reference_price_usd).into(),
                    max_limit_usd: format!("${:.2}", tk.max_limit_price_usd).into(),
                    note: tk.rationale.into(),
                }
            }
        })
        .collect();

    (banner, rows)
}

fn run_eval_and_update(
    ui_weak: slint::Weak<AppWindow>,
    market: Arc<AlignedMarket>,
    strat_idx: i32,
    capital_idr: f64,
    status_msg: String,
) {
    let t0 = Instant::now();
    let kind = StrategyKind::from_index(strat_idx);
    let results = run_strategy_matrix(kind, &market);
    let val = validate_pintu_gate(&results[2], &results[3], 10, 2000, 10.0);
    let (micro_banner, ticket_rows) = build_ticket_rows(kind, &market, capital_idr);
    let elapsed_ms = t0.elapsed().as_millis();

    let stress_rows: Vec<StressRow> = results
        .into_iter()
        .map(|r| StressRow {
            scenario: r.cost_scenario.into(),
            rt_bps: format!("{:.1}", r.round_trip_bps).into(),
            cagr: format!("{:.2}%", r.cagr_pct).into(),
            sharpe: format!("{:.2}", r.sharpe_ratio).into(),
            max_dd: format!("-{:.2}%", r.max_drawdown_pct).into(),
            turnover: format!("{:.1}%", r.annual_turnover_pct).into(),
            trades: format!("{}", r.total_trades).into(),
        })
        .collect();

    let last_date = market.dates[market.t_len - 1];
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(u) = ui_weak.upgrade() {
            u.set_is_busy(false);
            u.set_status_text(status_msg.into());
            u.set_gate_passed(val.passed_pintu_gate);
            u.set_gate_status((if val.passed_pintu_gate { "PASS" } else { "FAIL" }).into());
            u.set_gate_metrics(
                format!(
                    "WFE: {:.2}  |  95% Boot CI: [{:.2}, {:.2}]  |  DSR: {:.3}",
                    val.wfe_ratio, val.bootstrap_sharpe_ci_low, val.bootstrap_sharpe_ci_high, val.deflated_sharpe_prob
                )
                .into(),
            );
            u.set_micro_mode_banner(micro_banner.into());
            u.set_perf_footer(
                format!(
                    "Data s/d {} | Evaluasi + 2.000 Bootstrap selesai dalam {} ms | Pure Rust v2.2 Software Renderer",
                    last_date, elapsed_ms
                )
                .into(),
            );
            u.set_stress_rows(ModelRc::from(Rc::new(VecModel::from(stress_rows))));
            u.set_ticket_rows(ModelRc::from(Rc::new(VecModel::from(ticket_rows))));
        }
    });
}

fn load_all_from_db(
    db_path: &PathBuf,
) -> Result<(AlignedMarket, HashMap<String, Vec<DailyBar>>, Vec<StockScanResult>), String> {
    let store = SqliteMarketStore::open(db_path).map_err(|e| e.to_string())?;
    let mut taa_map = HashMap::new();
    for a in TAA_CORE_ASSETS {
        if let Ok(b) = store.load_bars(a.us_ticker) {
            taa_map.insert(a.us_ticker.to_string(), b);
        }
    }
    let unrate = store.load_macro("UNRATE").unwrap_or_default();
    let vix = store.load_macro("VIXCLS").unwrap_or_default();
    let aligned = AlignedMarket::align(&taa_map, &unrate, &vix, 20120101)?;

    let mut bars_map = HashMap::new();
    let mut scans = Vec::new();
    for a in XSTOCKS_SCANNER_ASSETS {
        if let Ok(b) = store.load_bars(a.us_ticker) {
            if let Some(scan) = analyze_stock(a, &b) {
                scans.push(scan);
            }
            bars_map.insert(a.us_ticker.to_string(), b);
        }
    }
    Ok((aligned, bars_map, scans))
}

fn resolve_db_path() -> PathBuf {
    let mut p = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    p.push("data");
    p.push("market.db");
    p
}

fn parse_idr(s: &str, default_val: f64) -> f64 {
    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    digits.parse::<f64>().unwrap_or(default_val)
}

fn format_idr(val: f64) -> String {
    let n = val.round() as i64;
    let s = n.to_string();
    let mut out = String::from("Rp ");
    let len = s.len();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out
}
