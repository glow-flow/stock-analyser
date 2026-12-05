use crate::models::{DailyBar, MacroPoint, PintuAsset};
use crate::store::SqliteMarketStore;
use chrono::{DateTime, Datelike, Utc};
use serde_json::Value;
use std::time::{Duration, Instant};

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

pub fn sync_all(
    store: &mut SqliteMarketStore,
    assets: &[PintuAsset],
    force_full: bool,
) -> (usize, usize, u128) {
    let start = Instant::now();
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(20))
        .user_agent(UA)
        .build();

    let mut synced = 0usize;
    let mut total_bars = 0usize;

    for asset in assets {
        let state = store.get_sync_state(asset.us_ticker).ok().flatten();
        let need_full = force_full || state.is_none();
        let range = if need_full { "15y" } else { "1mo" };

        match fetch_yahoo_daily(&agent, asset.us_ticker, range) {
            Ok(mut bars) if !bars.is_empty() => {
                let mut replace_all = need_full;
                if !need_full {
                    let mut drifted = false;
                    for b in &bars {
                        if let Ok(Some(cached)) = store.get_adj_close_on_date(asset.us_ticker, b.date_int) {
                            if cached > 0.0 && (b.adj_close - cached).abs() / cached > 0.0005 {
                                drifted = true;
                                break;
                            }
                        }
                    }
                    if drifted {
                        if let Ok(full_bars) = fetch_yahoo_daily(&agent, asset.us_ticker, "15y") {
                            if !full_bars.is_empty() {
                                bars = full_bars;
                                replace_all = true;
                            }
                        }
                    }
                }
                if store.upsert_bars(asset.us_ticker, &bars, replace_all).is_ok() {
                    synced += 1;
                    total_bars += bars.len();
                }
            }
            Ok(_) => {}
            Err(e) => eprintln!("[Sync] {} failed: {}", asset.us_ticker, e),
        }
    }

    // Best-effort FRED macro CSV (no API key needed)
    for sid in ["UNRATE", "VIXCLS"] {
        if let Ok(pts) = fetch_fred_csv(&agent, sid) {
            let _ = store.upsert_macro(sid, &pts);
        }
    }

    (synced, total_bars, start.elapsed().as_millis())
}

fn fetch_yahoo_daily(agent: &ureq::Agent, symbol: &str, range: &str) -> Result<Vec<DailyBar>, String> {
    let url = format!(
        "https://query1.finance.yahoo.com/v8/finance/chart/{symbol}?interval=1d&range={range}&events=div,splits&includeAdjustedClose=true"
    );
    let resp = agent.get(&url).call().map_err(|e| e.to_string())?;
    let v: Value = resp.into_json().map_err(|e| e.to_string())?;

    let result = v
        .get("chart")
        .and_then(|c| c.get("result"))
        .and_then(|r| r.get(0))
        .ok_or_else(|| "missing chart.result".to_string())?;

    let ts_arr = match result.get("timestamp").and_then(|t| t.as_array()) {
        Some(a) => a,
        None => return Ok(Vec::new()),
    };

    let quote = result
        .get("indicators")
        .and_then(|i| i.get("quote"))
        .and_then(|q| q.get(0))
        .ok_or_else(|| "missing quote".to_string())?;

    let opens = quote.get("open").and_then(|x| x.as_array()).ok_or("missing open")?;
    let highs = quote.get("high").and_then(|x| x.as_array()).ok_or("missing high")?;
    let lows = quote.get("low").and_then(|x| x.as_array()).ok_or("missing low")?;
    let closes = quote.get("close").and_then(|x| x.as_array()).ok_or("missing close")?;
    let vols = quote.get("volume").and_then(|x| x.as_array()).ok_or("missing volume")?;
    let adj_opt = result
        .get("indicators")
        .and_then(|i| i.get("adjclose"))
        .and_then(|a| a.get(0))
        .and_then(|a| a.get("adjclose"))
        .and_then(|a| a.as_array());

    let mut bars = Vec::with_capacity(ts_arr.len());
    for i in 0..ts_arr.len() {
        let Some(unix) = ts_arr[i].as_i64() else { continue };
        let Some(o) = opens.get(i).and_then(|x| x.as_f64()) else { continue };
        let Some(c) = closes.get(i).and_then(|x| x.as_f64()) else { continue };
        let h = highs.get(i).and_then(|x| x.as_f64()).unwrap_or(o);
        let l = lows.get(i).and_then(|x| x.as_f64()).unwrap_or(o);
        let ac = adj_opt
            .and_then(|a| a.get(i))
            .and_then(|x| x.as_f64())
            .unwrap_or(c);
        let vol = vols.get(i).and_then(|x| x.as_i64()).unwrap_or(0);
        if c <= 0.0 || ac <= 0.0 {
            continue;
        }
        let Some(dt) = DateTime::<Utc>::from_timestamp(unix, 0) else { continue };
        let date_int = dt.year() * 10000 + (dt.month() as i32) * 100 + (dt.day() as i32);
        bars.push(DailyBar {
            date_int,
            open: o,
            high: h,
            low: l,
            close: c,
            adj_close: ac,
            volume: vol,
        });
    }

    // Deduplicate same date (keep last)
    if bars.len() > 1 {
        let mut dedup = Vec::with_capacity(bars.len());
        for i in 0..bars.len() {
            if i == bars.len() - 1 || bars[i].date_int != bars[i + 1].date_int {
                dedup.push(bars[i]);
            }
        }
        return Ok(dedup);
    }
    Ok(bars)
}

fn fetch_fred_csv(agent: &ureq::Agent, series_id: &str) -> Result<Vec<MacroPoint>, String> {
    let url = format!("https://fred.stlouisfed.org/graph/fredgraph.csv?id={series_id}");
    let body = agent.get(&url).call().map_err(|e| e.to_string())?.into_string().map_err(|e| e.to_string())?;
    let mut pts = Vec::with_capacity(1000);
    for line in body.lines().skip(1) {
        let Some((d_str, v_str)) = line.split_once(',') else { continue };
        if v_str.is_empty() || v_str.starts_with('.') {
            continue;
        }
        let parts: Vec<&str> = d_str.split('-').collect();
        if parts.len() != 3 {
            continue;
        }
        if let (Ok(y), Ok(m), Ok(d), Ok(val)) = (
            parts[0].parse::<i32>(),
            parts[1].parse::<i32>(),
            parts[2].parse::<i32>(),
            v_str.parse::<f64>(),
        ) {
            pts.push(MacroPoint {
                date_int: y * 10000 + m * 100 + d,
                value: val,
            });
        }
    }
    Ok(pts)
}
