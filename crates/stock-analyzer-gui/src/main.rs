#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use quant_core::engine::AlignedMarket;
use quant_core::store::SqliteMarketStore;
use quant_core::strategies::{generate_live_tickets, run_strategy_matrix, StrategyKind};
use quant_core::sync::sync_all;
use quant_core::universe::TAA_CORE_ASSETS;
use quant_core::validation::validate_pintu_gate;
use slint::{ModelRc, VecModel};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Instant;

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;
    let cached_market: Arc<Mutex<Option<Arc<AlignedMarket>>>> = Arc::new(Mutex::new(None));

    // Helper to load offline DB on startup if already cached
    {
        let ui_weak = ui.as_weak();
        let cache_clone = Arc::clone(&cached_market);
        std::thread::spawn(move || {
            let db_path = resolve_db_path();
            if db_path.exists() {
                if let Ok(m) = load_aligned_from_db(&db_path) {
                    let m_arc = Arc::new(m);
                    *cache_clone.lock().unwrap() = Some(Arc::clone(&m_arc));
                    run_eval_and_update(ui_weak, m_arc, 0, 5_000_000.0, "Offline cache siap (0 ms network).".to_string());
                }
            }
        });
    }

    // Sync & Run button
    {
        let ui_weak = ui.as_weak();
        let cache_clone = Arc::clone(&cached_market);
        ui.on_sync_and_run(move || {
            let Some(u) = ui_weak.upgrade() else { return };
            let strat_idx = u.get_selected_strategy();
            let cap = parse_idr(&u.get_capital_idr());
            u.set_is_busy(true);
            u.set_status_text("Syncing data pasar AS (Yahoo v8 + FRED)...".into());

            let w = ui_weak.clone();
            let cache = Arc::clone(&cache_clone);
            std::thread::spawn(move || {
                let db_path = resolve_db_path();
                let res = (|| -> Result<(Arc<AlignedMarket>, String), String> {
                    let mut store = SqliteMarketStore::open(&db_path).map_err(|e| e.to_string())?;
                    let (ok, bars, ms) = sync_all(&mut store, TAA_CORE_ASSETS, false);
                    let m = load_aligned_from_db(&db_path)?;
                    Ok((Arc::new(m), format!("Synced {ok}/{} aset ({bars} bar) dalam {ms} ms", TAA_CORE_ASSETS.len())))
                })();

                match res {
                    Ok((m_arc, msg)) => {
                        *cache.lock().unwrap() = Some(Arc::clone(&m_arc));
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

    // Strategy changed (instant offline recompute!)
    {
        let ui_weak = ui.as_weak();
        let cache_clone = Arc::clone(&cached_market);
        ui.on_strategy_changed(move |idx| {
            let Some(u) = ui_weak.upgrade() else { return };
            let cap = parse_idr(&u.get_capital_idr());
            let m_opt = cache_clone.lock().unwrap().clone();
            if let Some(m_arc) = m_opt {
                let w = ui_weak.clone();
                std::thread::spawn(move || {
                    run_eval_and_update(w, m_arc, idx, cap, "Evaluasi ulang 100% offline.".to_string());
                });
            }
        });
    }

    // Capital changed (re-calculate IDR allocations immediately)
    {
        let ui_weak = ui.as_weak();
        let cache_clone = Arc::clone(&cached_market);
        ui.on_capital_changed(move |cap_str| {
            let Some(u) = ui_weak.upgrade() else { return };
            let idx = u.get_selected_strategy();
            let cap = parse_idr(&cap_str);
            let m_opt = cache_clone.lock().unwrap().clone();
            if let Some(m_arc) = m_opt {
                let kind = StrategyKind::from_index(idx);
                let tickets = generate_live_tickets(kind, &m_arc, 15.0);
                let rows: Vec<TicketRow> = tickets
                    .into_iter()
                    .map(|tk| TicketRow {
                        pintu_symbol: tk.pintu_symbol.into(),
                        us_ticker: tk.us_ticker.into(),
                        weight: format!("{:.1}%", tk.target_weight_pct).into(),
                        idr_amount: format_idr(cap * (tk.target_weight_pct / 100.0)).into(),
                        ref_usd: format!("${:.2}", tk.reference_price_usd).into(),
                        max_limit_usd: format!("${:.2}", tk.max_limit_price_usd).into(),
                        note: tk.rationale.into(),
                    })
                    .collect();
                u.set_ticket_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
            }
        });
    }

    ui.run()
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
    let tickets = generate_live_tickets(kind, &market, 15.0);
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

    let ticket_rows: Vec<TicketRow> = tickets
        .into_iter()
        .map(|tk| TicketRow {
            pintu_symbol: tk.pintu_symbol.into(),
            us_ticker: tk.us_ticker.into(),
            weight: format!("{:.1}%", tk.target_weight_pct).into(),
            idr_amount: format_idr(capital_idr * (tk.target_weight_pct / 100.0)).into(),
            ref_usd: format!("${:.2}", tk.reference_price_usd).into(),
            max_limit_usd: format!("${:.2}", tk.max_limit_price_usd).into(),
            note: tk.rationale.into(),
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
            u.set_perf_footer(
                format!(
                    "Data s/d {} | 5 Skenario Biaya + 2.000 Bootstrap selesai dalam {} ms | Pure Rust Software Renderer",
                    last_date, elapsed_ms
                )
                .into(),
            );
            u.set_stress_rows(ModelRc::from(Rc::new(VecModel::from(stress_rows))));
            u.set_ticket_rows(ModelRc::from(Rc::new(VecModel::from(ticket_rows))));
        }
    });
}

fn load_aligned_from_db(db_path: &PathBuf) -> Result<AlignedMarket, String> {
    let store = SqliteMarketStore::open(db_path).map_err(|e| e.to_string())?;
    let mut map = HashMap::new();
    for a in TAA_CORE_ASSETS {
        if let Ok(b) = store.load_bars(a.us_ticker) {
            map.insert(a.us_ticker.to_string(), b);
        }
    }
    let unrate = store.load_macro("UNRATE").unwrap_or_default();
    let vix = store.load_macro("VIXCLS").unwrap_or_default();
    AlignedMarket::align(&map, &unrate, &vix, 20120101)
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

fn parse_idr(s: &str) -> f64 {
    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    digits.parse::<f64>().unwrap_or(5_000_000.0)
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
