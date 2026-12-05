use quant_core::engine::AlignedMarket;
use quant_core::store::SqliteMarketStore;
use quant_core::strategies::{generate_live_tickets, run_strategy_matrix, StrategyKind};
use quant_core::sync::sync_all;
use quant_core::universe::TAA_CORE_ASSETS;
use quant_core::validation::validate_pintu_gate;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let db_path = resolve_db_path();
    println!("======================================================================");
    println!("  STOCK ANALYZER v2 (Pure Rust) - PINTU REALITY GATE BENCHMARK");
    println!("======================================================================");
    println!("DB: {}", db_path.display());

    let mut store = SqliteMarketStore::open(&db_path).expect("failed to open SQLite DB");

    println!("\n[1/3] Syncing Pintu Spot Universe (Yahoo v8 + FRED)...");
    let (synced, bars_count, sync_ms) = sync_all(&mut store, TAA_CORE_ASSETS, false);
    println!("      Synced {}/{} assets ({} bars) in {} ms", synced, TAA_CORE_ASSETS.len(), bars_count, sync_ms);

    println!("\n[2/3] Loading aligned SoA tensor from SQLite WAL (100% Offline)...");
    let t_load = Instant::now();
    let mut bars_map = HashMap::new();
    for a in TAA_CORE_ASSETS {
        if let Ok(b) = store.load_bars(a.us_ticker) {
            bars_map.insert(a.us_ticker.to_string(), b);
        }
    }
    let unrate = store.load_macro("UNRATE").unwrap_or_default();
    let vix = store.load_macro("VIXCLS").unwrap_or_default();
    let market = AlignedMarket::align(&bars_map, &unrate, &vix, 20120101)
        .expect("failed to align market data");
    println!(
        "      Loaded {} assets x {} trading days ({}..{}) in {} ms",
        market.n_assets,
        market.t_len,
        market.dates[0],
        market.dates[market.t_len - 1],
        t_load.elapsed().as_millis()
    );

    println!("\n[3/3] Running Parallel Pintu Reality Gate Stress Matrix (S0..S4)...");
    let t_bt = Instant::now();

    for kind in StrategyKind::ALL {
        println!("\n--- {} ---", kind.display_name());
        println!("{:<32} | {:>6} | {:>6} | {:>6} | {:>6} | {:>6} | {:>6}",
            "Scenario", "RT bps", "CAGR%", "Sharpe", "MaxDD%", "TO%/yr", "Trades");
        println!("{}", "-".repeat(86));

        let results = run_strategy_matrix(kind, &market);
        for r in &results {
            println!("{:<32} | {:>6.1} | {:>6.2} | {:>6.2} | {:>6.2} | {:>6.1} | {:>6}",
                r.cost_scenario, r.round_trip_bps, r.cagr_pct, r.sharpe_ratio,
                r.max_drawdown_pct, r.annual_turnover_pct, r.total_trades);
        }

        let val = validate_pintu_gate(&results[2], &results[3], 10, 2000, 10.0);
        println!(
            "  >> PINTU REALITY GATE: {} | WFE={:.2} | 95% Boot CI=[{:.2}, {:.2}] | DSR={:.3}",
            if val.passed_pintu_gate { "PASS" } else { "FAIL" },
            val.wfe_ratio, val.bootstrap_sharpe_ci_low, val.bootstrap_sharpe_ci_high, val.deflated_sharpe_prob
        );

        let tickets = generate_live_tickets(kind, &market, 15.0);
        println!("  >> LIVE ACTION TICKET (Pintu Pro Maker Limit):");
        for tk in tickets {
            println!("     * {:<7} ({:<4}) : {:>5.1}% | Ref=${:.2} | MaxLimit=${:.2}",
                tk.pintu_symbol, tk.us_ticker, tk.target_weight_pct, tk.reference_price_usd, tk.max_limit_price_usd);
        }
    }

    println!("\n======================================================================");
    println!("  Total Parallel Backtest + 6,000 Bootstrap Resamples: {} ms", t_bt.elapsed().as_millis());
    println!("======================================================================");
}

fn resolve_db_path() -> PathBuf {
    let mut p = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    p.push("data");
    p.push("market.db");
    p
}
