use crate::models::{PintuAsset, PintuIssuer};

/// Verified Pintu Spot tokenized ETFs & safe-haven assets (Dec 2026).
pub const TAA_CORE_ASSETS: &[PintuAsset] = &[
    PintuAsset { us_ticker: "SPY",  pintu_symbol: "SPYX",    category: "ETF_Equity",    issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "QQQ",  pintu_symbol: "QQQX",    category: "ETF_Equity",    issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "TIP",  pintu_symbol: "TIPon",   category: "ETF_Canary",    issuer: PintuIssuer::Ondo24x5,    min_order_idr: 100_000 },
    PintuAsset { us_ticker: "SGOV", pintu_symbol: "SGOVon",  category: "ETF_Defensive", issuer: PintuIssuer::Ondo24x5,    min_order_idr: 100_000 },
    PintuAsset { us_ticker: "SHY",  pintu_symbol: "USFRon",  category: "ETF_Defensive", issuer: PintuIssuer::Ondo24x5,    min_order_idr: 100_000 },
    PintuAsset { us_ticker: "IEF",  pintu_symbol: "BLKHIon", category: "ETF_Bond",      issuer: PintuIssuer::Ondo24x5,    min_order_idr: 100_000 },
    PintuAsset { us_ticker: "GLD",  pintu_symbol: "IAUon",   category: "Gold",          issuer: PintuIssuer::Ondo24x5,    min_order_idr: 100_000 },
];

pub fn to_pintu_symbol(us_ticker: &str) -> String {
    for a in TAA_CORE_ASSETS {
        if a.us_ticker.eq_ignore_ascii_case(us_ticker) {
            return a.pintu_symbol.to_string();
        }
    }
    us_ticker.to_string()
}
