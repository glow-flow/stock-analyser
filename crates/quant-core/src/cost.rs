/// Realistic Indonesian Pintu Pro Spot & Tokenized Stocks transaction cost model (Dec 2026).
/// Maker 12 bps / Taker 17 bps + CFX 0.555 bps (Oct 2026) + PMK 50/2025 PPh 22 21 bps on sell.
#[derive(Clone, Copy, Debug)]
pub struct PintuCostModel {
    pub name: &'static str,
    pub fee_bps_per_side: f64,
    pub cfx_bps_per_side: f64,
    pub sell_pph22_bps: f64,
    pub half_spread_bps: f64,
    pub fx_spread_bps_per_side: f64,
}

impl PintuCostModel {
    #[inline]
    pub fn buy_total_bps(&self) -> f64 {
        self.fee_bps_per_side + self.cfx_bps_per_side + self.half_spread_bps + self.fx_spread_bps_per_side
    }

    #[inline]
    pub fn sell_total_bps(&self) -> f64 {
        self.fee_bps_per_side + self.cfx_bps_per_side + self.sell_pph22_bps + self.half_spread_bps + self.fx_spread_bps_per_side
    }

    #[inline]
    pub fn round_trip_bps(&self) -> f64 {
        self.buy_total_bps() + self.sell_total_bps()
    }

    #[inline]
    pub fn buy_cost_frac(&self) -> f64 {
        self.buy_total_bps() * 1e-4
    }

    #[inline]
    pub fn sell_cost_frac(&self) -> f64 {
        self.sell_total_bps() * 1e-4
    }

    pub const REALITY_MATRIX: [PintuCostModel; 5] = [
        PintuCostModel {
            name: "S0: Gross Ideal (0 bps)",
            fee_bps_per_side: 0.0, cfx_bps_per_side: 0.0, sell_pph22_bps: 0.0, half_spread_bps: 0.0, fx_spread_bps_per_side: 0.0,
        },
        PintuCostModel {
            name: "S1: Pintu Pro Maker (USDT)",
            fee_bps_per_side: 12.0, cfx_bps_per_side: 0.555, sell_pph22_bps: 21.0, half_spread_bps: 5.0, fx_spread_bps_per_side: 0.0,
        },
        PintuCostModel {
            name: "S2: Pintu Pro Taker (Baseline)",
            fee_bps_per_side: 17.0, cfx_bps_per_side: 0.555, sell_pph22_bps: 21.0, half_spread_bps: 12.0, fx_spread_bps_per_side: 0.0,
        },
        PintuCostModel {
            name: "S3: Pintu Stress / Off-Hours",
            fee_bps_per_side: 17.0, cfx_bps_per_side: 0.555, sell_pph22_bps: 21.0, half_spread_bps: 32.0, fx_spread_bps_per_side: 0.0,
        },
        PintuCostModel {
            name: "S4: Pintu IDR Direct + FX",
            fee_bps_per_side: 17.0, cfx_bps_per_side: 0.555, sell_pph22_bps: 21.0, half_spread_bps: 20.0, fx_spread_bps_per_side: 25.0,
        },
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pintu_cost_math() {
        let maker = PintuCostModel::REALITY_MATRIX[1];
        assert!((maker.round_trip_bps() - 56.11).abs() < 0.01);
        let taker = PintuCostModel::REALITY_MATRIX[2];
        assert!((taker.round_trip_bps() - 80.11).abs() < 0.01);
    }
}
