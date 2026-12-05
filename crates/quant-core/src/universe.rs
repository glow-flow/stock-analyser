use crate::models::{PintuAsset, PintuIssuer};

/// Verified Pintu Spot tokenized ETFs & safe-haven assets (Dec 2026) for 14-year TAA.
pub const TAA_CORE_ASSETS: &[PintuAsset] = &[
    PintuAsset { us_ticker: "SPY",  pintu_symbol: "SPYX",    category: "ETF_Equity",    issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "QQQ",  pintu_symbol: "QQQX",    category: "ETF_Equity",    issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "TIP",  pintu_symbol: "TIPon",   category: "ETF_Canary",    issuer: PintuIssuer::Ondo24x5,    min_order_idr: 100_000 },
    PintuAsset { us_ticker: "SGOV", pintu_symbol: "SGOVon",  category: "ETF_Defensive", issuer: PintuIssuer::Ondo24x5,    min_order_idr: 100_000 },
    PintuAsset { us_ticker: "SHY",  pintu_symbol: "USFRon",  category: "ETF_Defensive", issuer: PintuIssuer::Ondo24x5,    min_order_idr: 100_000 },
    PintuAsset { us_ticker: "IEF",  pintu_symbol: "BLKHIon", category: "ETF_Bond",      issuer: PintuIssuer::Ondo24x5,    min_order_idr: 100_000 },
    PintuAsset { us_ticker: "GLD",  pintu_symbol: "GLDX",    category: "Gold",          issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
];

/// Verified Pintu Rp11.000-minimum universe (xStocks + early-wave Ondo tokens, Dec 2026).
pub const XSTOCKS_SCANNER_ASSETS: &[PintuAsset] = &[
    PintuAsset { us_ticker: "SPY",   pintu_symbol: "SPYX",   category: "ETF_Index",    issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "QQQ",   pintu_symbol: "QQQX",   category: "ETF_Index",    issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "GLD",   pintu_symbol: "GLDX",   category: "ETF_Safe",     issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "TLT",   pintu_symbol: "TLTON",  category: "ETF_Safe",     issuer: PintuIssuer::Ondo24x5,    min_order_idr: 11_000 },
    PintuAsset { us_ticker: "NVDA",  pintu_symbol: "NVDAX",  category: "Single_Stock", issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "AVGO",  pintu_symbol: "AVGOON", category: "Single_Stock", issuer: PintuIssuer::Ondo24x5,    min_order_idr: 11_000 },
    PintuAsset { us_ticker: "AMD",   pintu_symbol: "AMDON",  category: "Single_Stock", issuer: PintuIssuer::Ondo24x5,    min_order_idr: 11_000 },
    PintuAsset { us_ticker: "AAPL",  pintu_symbol: "AAPLX",  category: "Single_Stock", issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "MSFT",  pintu_symbol: "MSFTX",  category: "Single_Stock", issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "GOOGL", pintu_symbol: "GOOGLX", category: "Single_Stock", issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "AMZN",  pintu_symbol: "AMZNX",  category: "Single_Stock", issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "META",  pintu_symbol: "METAX",  category: "Single_Stock", issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "TSLA",  pintu_symbol: "TSLAX",  category: "Single_Stock", issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "COIN",  pintu_symbol: "COINX",  category: "Crypto_Proxy", issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "MSTR",  pintu_symbol: "MSTRON", category: "Crypto_Proxy", issuer: PintuIssuer::Ondo24x5,    min_order_idr: 11_000 },
];

/// Combined deduplicated universe for full SQLite sync (TAA + 15 Rp11k Scanner assets).
pub const ALL_SYNC_ASSETS: &[PintuAsset] = &[
    PintuAsset { us_ticker: "SPY",   pintu_symbol: "SPYX",    category: "ETF_Equity",    issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "QQQ",   pintu_symbol: "QQQX",    category: "ETF_Equity",    issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "TIP",   pintu_symbol: "TIPon",   category: "ETF_Canary",    issuer: PintuIssuer::Ondo24x5,    min_order_idr: 100_000 },
    PintuAsset { us_ticker: "SGOV",  pintu_symbol: "SGOVon",  category: "ETF_Defensive", issuer: PintuIssuer::Ondo24x5,    min_order_idr: 100_000 },
    PintuAsset { us_ticker: "SHY",   pintu_symbol: "USFRon",  category: "ETF_Defensive", issuer: PintuIssuer::Ondo24x5,    min_order_idr: 100_000 },
    PintuAsset { us_ticker: "IEF",   pintu_symbol: "BLKHIon", category: "ETF_Bond",      issuer: PintuIssuer::Ondo24x5,    min_order_idr: 100_000 },
    PintuAsset { us_ticker: "GLD",   pintu_symbol: "GLDX",    category: "Gold",          issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "TLT",   pintu_symbol: "TLTON",   category: "ETF_Safe",      issuer: PintuIssuer::Ondo24x5,    min_order_idr: 11_000 },
    PintuAsset { us_ticker: "NVDA",  pintu_symbol: "NVDAX",   category: "Single_Stock",  issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "AVGO",  pintu_symbol: "AVGOON",  category: "Single_Stock",  issuer: PintuIssuer::Ondo24x5,    min_order_idr: 11_000 },
    PintuAsset { us_ticker: "AMD",   pintu_symbol: "AMDON",   category: "Single_Stock",  issuer: PintuIssuer::Ondo24x5,    min_order_idr: 11_000 },
    PintuAsset { us_ticker: "AAPL",  pintu_symbol: "AAPLX",   category: "Single_Stock",  issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "MSFT",  pintu_symbol: "MSFTX",   category: "Single_Stock",  issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "GOOGL", pintu_symbol: "GOOGLX",  category: "Single_Stock",  issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "AMZN",  pintu_symbol: "AMZNX",   category: "Single_Stock",  issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "META",  pintu_symbol: "METAX",   category: "Single_Stock",  issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "TSLA",  pintu_symbol: "TSLAX",   category: "Single_Stock",  issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "COIN",  pintu_symbol: "COINX",   category: "Crypto_Proxy",  issuer: PintuIssuer::XStocks24x7, min_order_idr: 11_000 },
    PintuAsset { us_ticker: "MSTR",  pintu_symbol: "MSTRON",  category: "Crypto_Proxy",  issuer: PintuIssuer::Ondo24x5,    min_order_idr: 11_000 },
];

pub fn to_pintu_symbol(us_ticker: &str) -> String {
    for a in ALL_SYNC_ASSETS {
        if a.us_ticker.eq_ignore_ascii_case(us_ticker) {
            return a.pintu_symbol.to_string();
        }
    }
    us_ticker.to_string()
}

pub fn find_asset_by_pintu(pintu_symbol: &str) -> Option<&'static PintuAsset> {
    ALL_SYNC_ASSETS
        .iter()
        .find(|a| a.pintu_symbol.eq_ignore_ascii_case(pintu_symbol))
}
