# MASTER PLAN: Stock Analyzer v2 (Pintu-Ready Native Desktop Quant Platform)

**Tanggal Penyusunan:** 5 Desember 2026  
**Target Lokasi Proyek:** `C:\Users\ASUS\Desktop\stock-analyzer\`  
**Sumber Migrasi (Arsip):** `C:\Users\ASUS\Desktop\01_Projects\_Archive\crypto analyzer\`  
**Target Hardware:** ASUS X441BA (AMD A4-9125 2C/2T, RAM 3,88 GB / Free ~1,38 GB, Windows 10 non-Admin, Disk Free 145 GB)  
**Target Venue Eksekusi:** Pintu Pro Spot (Tokenized US Stocks & ETFs: `xStocks` akhiran `X` & `Ondo` akhiran `-on`), dengan kompatibilitas opsional Pluang US Stocks / Gotrade Indonesia.

---

## 1. Diagnosa Masalah Versi Lama (Kenapa Harus Dirombak Total)

1. **Regime Decay & Turnover Terlalu Tinggi**: Strategi lama (`engine/xsec.py`, hold 15–30 hari) menghasilkan **101 trade/tahun** di OOS terbaru (Des 2025 – Des 2026) yang secara akademis masuk zona *short-term return reversal*, sehingga di baseline 4 bps saja OOS anjlok ke **PF 1,05 / +0,021R** (6 bulan berturut-turut Jul–Des 2026 minus `-6,49R`).
2. **Hancur oleh Biaya Riil Pintu**: Pada biaya realistis Pintu Pro Spot (`40–60 bps/side` termasuk fee maker/taker, CFX, PPh 22 0,21%, dan spread), strategi lama langsung rugi **-11,0R hingga -18,2R** (Max DD 15R–20R).
3. **Bloat Runtime & RAM**: Stack lama (Python FastAPI + LightGBM + Pandas + Browser/Chrome UI) terlalu berat untuk ASUS X441BA dengan sisa RAM ~1,38 GB.

---

## 2. Keputusan Arsitektur Tech Stack (Super Cepat & Ringan di RAM 4 GB)

### Pilihan Final: **C# (.NET 10 LTS Portable ZIP) + WinForms + ScottPlot 5 + SQLite WAL**

| Kriteria | C# .NET 10 + WinForms + ScottPlot 5 (PILIHAN UTAMA) | Rust + Slint / egui | Tauri v2 / WebView2 |
| :--- | :--- | :--- | :--- |
| **RAM Idle / Aktif** | **~35–70 MB** (target < 80 MB terpenuhi) | Slint ~14–30 MB; egui ~65–185 MB | 142–340+ MB (terlalu berat) |
| **Cold Startup** | **~0,4–0,9 detik** | 0,05–0,2 detik | 0,5–1,5 detik |
| **Compile di AMD A4-9125** | **2–5 detik** (aman di 4 GB RAM) | **5–15+ menit, risiko OOM/thrashing** (LLVM puncak 6–11 GB RAM) | Berat (~80+ detik) |
| **Setup Non-Admin Win10** | **Sangat mudah** (ekstrak ZIP `.NET 10 SDK` ke user folder) | Rumit (MSVC butuh Admin; wajib MinGW GNU manual) | Mudah |
| **Chart Candlestick Native** | **Siap pakai** (`ScottPlot.WinForms` SkiaSharp CPU rasterizer) | Belum native (butuh custom `plotters` buffer) | Lightweight Charts (mahal RAM) |

*Catatan Ekspansi (Opsional Fase 5)*: Jika suatu saat butuh *grid-search* ratusan ribu kombinasi, core backtest dapat dikompilasi sebagai `quant_core.dll` (Rust) via GitHub Actions lalu dipanggil lewat P/Invoke dari UI C# WinForms.

---

## 3. Realitas Pasar & Biaya Pintu (Per Desember 2026)

- **Ekosistem Aset Spot Pintu (>180 aset tertokenisasi)**:
  - **xStocks (`X`, Backed Finance, 24/7)**: `SPYX`, `QQQX`, `AAPLX`, `NVDAX`, `MSFTX`, `GOOGLX`, `AMZNX`, `METAX`, `TSLAX`.
  - **Ondo (`-on`, 24/5, min. order Rp100.000)**: `SGOVon` (0–3M US Treasury), `USFRon` (Floating Treasury), `TIPon` (iShares TIPS Bond — *Canary*), `IAUon` (Gold ETF), `SLVON`, plus saham AI/semikonduktor (`PLTRON`, `MUon`, `ARMon`, `QCOMon`).
  - **Safe-Haven Kripto**: `PAXG`, `XAUT` (tracking spot emas paling akurat), `USDT`.
- **Struktur Biaya Eksplisit Pintu Pro Spot (Efektif 1 Okt 2026 & PMK 50/2025)**:
  - **Maker (Limit Order)**: Beli `0,12% + 0,00555% CFX = 0,12555%` | Jual `0,12% + 0,00555% CFX + 0,21% PPh 22 = 0,33555%` -> **46,11 bps RT**.
  - **Taker (Market Order)**: Beli `0,17555%` | Jual `0,38555%` -> **56,11 bps RT**.
  - **Implisit (Spread + FX)**: Saat bursa AS buka (21:35–04:00 WIB musim dingin / 20:35–03:00 WIB musim panas) dengan pool USDT: total realistis **60–95 bps RT**. Saat jam tutup/akhir pekan: bisa melebar ke **120–150+ bps RT** (WAJIB HINDARI eksekusi di luar jam bursa AS).
- **Keterbatasan Order**: Pintu Pro Spot mendukung **Market, Limit (GTC/IOC/FOK), dan Stop-Limit**, tetapi **BELUM ada Trailing Stop / OCO native** dan **BELUM ada public retail API**.
- **Aturan Wajib**: 100% **Spot (tanpa leverage / jangan pakai Pintu Futures)**, eksekusi selalu pakai **Limit Order (Maker)** pada jam bursa AS buka.

---

## 4. Desain Strategi Quant Baru (Low-Turnover & Tahan Biaya 80–120 bps RT)

### Strategi Utama (Tier 1 — Rekomendasi Deploy Pintu): **HAA-Simple + Anti-Churn Buffer (Rotasi Bulanan)**
Dirancang khusus menggunakan 100% aset yang tersedia di **Pintu Spot** dengan estimasi turnover **50%–100%/tahun** (beban fee ~0,5%–0,9%/tahun, sangat tahan biaya Pintu):
- **Aset Canary (Detektor Inflasi & Suku Bunga)**: `TIP` (`TIPon` di Pintu)
- **Aset Risk-On**: `SPY` (`SPYX`) dan/atau `QQQ` (`QQQX`), opsional `IAU`/`GLD` (`IAUon`/`XAUT`)
- **Aset Risk-Off (Defensif)**: `SGOV` (`SGOVon`) atau `SHY`/`USDT`
- **Formula Momentum 1-3-6-12** (evaluasi **1×/bulan** pada penutupan hari bursa terakhir, memakai *dividend-adjusted close*):
  $$M_{\text{HAA}}(i, t) = \frac{R_{1\text{m}}(i, t) + R_{3\text{m}}(i, t) + R_{6\text{m}}(i, t) + R_{12\text{m}}(i, t)}{4}$$
- **Aturan Masuk/Keluar + Hysteresis Buffer ($\pm 1,0\%$ Anti-Churn)**:
  - **Risk-On**: Jika $M_{\text{HAA}}(\text{TIP}, t) > 0$ DAN $M_{\text{HAA}}(\text{SPY}, t) > 0$ -> Alokasi 100% ke `SPYX` (atau 50% `SPYX` + 50% terkuat antara `QQQX` / `IAUon`).
  - **Risk-Off**: Jika $M_{\text{HAA}}(\text{TIP}, t) < -0,01$ ATAU $M_{\text{HAA}}(\text{SPY}, t) < -0,01$ -> Pindah 100% ke aset defensif terkuat (`SGOVon` / `USDT`).
  - **Zona Mati ($\pm 1,0\%$)**: Jika sedang memegang posisi dan skor hanya bergeser tipis di dalam $\pm 1,0\%$, **HOLD** (jangan *switch* agar tidak membakar fee + PPh 22).

### Strategi Alternatif / Pendamping (Tier 2 — Ultra-Low Turnover): **LAA (Lethargic Asset Allocation)**
- Turnover hanya **22%–32%/tahun** (fee drag ~0,25%/tahun).
- **75% Core Pasif** (rebalance 1×/tahun atau saat drift > 5%): 25% `SPYX` + 25% `IAUon`/`XAUT` + 25% Obligasi/Kas (`SGOVon`/`TIPon`).
- **25% Taktis** (evaluasi 1×/bulan): Pegang `QQQX`, pindah ke `SGOVon`/`USDT` HANYA jika `SPY < 200-SMA * 0,98` (buffer 2%) **DAN** tingkat pengangguran AS (`UNRATE` via FRED) di atas SMA-12 bulannya.

### Strategi Opsional (Tier 3 — Saham Individual Terkonsentrasi): **Quarterly 12-1 Stock Momentum + Regime & Earnings Guard**
Hanya diaktifkan jika lulus *Pintu Reality Gate* pada backtest:
- **Universe**: Saham large-cap AS yang terverifikasi ada di Pintu Spot (`AAPLX`, `NVDAX`, `MSFTX`, `GOOGLX`, `AMZNX`, `METAX`, `TSLAX`, dll.).
- **Sinyal**: Momentum **12-1 bulan** (return 252 hari dengan **skip 21 hari terakhir** untuk menghindari *short-term reversal*), rebalance **kuartalan** atau bulanan dengan **Rank Buffer ($K=3\text{–}5, B=3$)** dan **Weight Drift Threshold 4%**.
- **Position Sizing**: **Inverse-Volatility** ($w_i \propto 1/\hat{\sigma}_{i,63\text{d}}$, cap 35%/saham) + **Portfolio Vol-Targeting** (target 12%–15%, batas leverage 1,0x).
- **Catastrophe Stop**: **Locked Chandelier Exit `3,5–4,0× ATR(22)`** (ratcheted, tidak pernah mundur) — bukan SL ketat 2×ATR.
- **Guardrail Event ($0, Tanpa LLM Wajib)**:
  - **Regime Filter**: `SPY > 200-SMA * 0,98` + `VIX/VIX3M < 1,0`.
  - **Earnings H-3 Filter**: Blokir *new entry* jika laporan keuangan emiten dalam H-3 s/d H-0 (via Alpha Vantage bulk CSV + Finnhub BMO/AMC).
  - **SEC EDGAR Form 8-K Hard-Veto**: Blokir otomatis jika muncul Item `3.01` (Delisting), `4.02` (Restatement), `5.02` (CEO/CFO mundur mendadak).

---

## 5. Data Pipeline Gratis, Stabil & 100% Offline (< 2 Detik/Sync)

- **Harga EOD Saham & ETF (Utama)**: **Alpaca Market Data API (Basic Plan, Gratis, 200 req/menit)** — 1 batch HTTP/2 request untuk 100 ticker sekaligus dengan `adjustment=all`.
- **Data Makro & Regime (Utama)**: **FRED API (Gratis permanen, 120 req/menit)** — seri `VIXCLS`, `DGS10`, `DGS2`, `UNRATE`.
- **Fallback & Corporate Action Verifier**: **Tiingo Starter (Gratis)** & **Yahoo Finance v8 JSON** (fallback darurat). *(Stooq dibuang karena anti-bot JS 2026).*
- **Earnings & Veto ($0)**: **Alpha Vantage `EARNINGS_CALENDAR`** (1 bulk call/hari) + **Finnhub** (BMO/AMC & news) + **SEC EDGAR API** (10 req/dtk).
- **Storage Lokal**: **SQLite 3 (`PRAGMA journal_mode=WAL; WITHOUT ROWID`)** pada `data/market.db`.
- **Anti-Split Corrupt**: Setiap delta-sync menarik mundur **3 hari bursa** (*overlap drift detection*); jika `adj_close` overlap berbeda > 0,01% karena split/dividen baru, sistem otomatis re-fetch 2 tahun khusus ticker tersebut secara atomik.

---

## 6. Arsitektur Portfolio Backtest Engine & Pintu Reality Gate

Engine ditulis dalam **C# (.NET 10)** menggunakan **Structure of Arrays (SoA `double[]`)**, `readonly struct`, `Span<double>`, dan `Parallel.For` zero-allocation:
1. **Portfolio-Level Replay (Sell-Before-Buy)**: Shared cash pool, eksekusi seluruh `SELL` dulu (potong fee + PPh 22 0,21%), baru alokasikan kas bersih ke `BUY` dengan *cash buffer* 1–2% + dukungan `CorporateActionMode::TokenRebase` (dividen jadi tambahan unit token seperti xStocks/Ondo).
2. **Pintu Cost Model**: Memodelkan eksplisit (Maker 12 bps / Taker 17 bps + CFX 0,555 bps + PPh 22 21 bps jual) + implisit (*dynamic half-spread* berbasis `ATR/Price` + penalti *off-hours* + opsi FX spread IDR/USDT).
3. **Pintu Reality Gate (Wajib Lulus Sebelum Live)**:
   - **Walk-Forward Analysis (WFA)**: WFE > 0,50 across 5 folds.
   - **CPCV + PBO**: Probability of Backtest Overfitting **PBO < 0,20**.
   - **Deflated Sharpe Ratio (DSR)**: **DSR ≥ 0,95** (koreksi multiple testing).
   - **Stationary Block Bootstrap** ($B = 2.000$): Batas bawah 95% CI Sharpe **> 0**.
   - **Automated Fee Sensitivity Matrix**: Harus tetap profit (Net Sharpe > 0,7 & Max DD terkendali) pada skenario **S2 Pintu Pro Taker (76–95 bps RT)** dan bertahan positif di **S3 Stress (120–150 bps RT)**.

---

## 7. Desain UX "Human-in-the-Loop" (Action Ticket & Slippage Tracker)

1. **Action Ticket / Rebalance Sheet**:
   - Menampilkan kartu eksekusi bersih terpisah dari chart: Arah (`BUY`/`SELL`/`HOLD`), Ticker Pintu (`SPYX`, `SGOVon`, dll.), Nominal IDR bulat, **Max Limit Price** (untuk masuk sebagai Maker 0,12% di Pintu Pro — jika harga pasar melewati batas ini, instruksinya **SKIP**), Level Invalidasi/SL, dan 1 baris alasan sinyal.
   - Dilengkapi *Stale-Data Guard* (blokir tiket jika data basi) dan *Drift Threshold* (abaikan perubahan bobot < 3%).
2. **Real Fill & Slippage Tracker**:
   - Mencatat *Reference Price* vs *Real Fill Price* di HP untuk menghitung *Execution Drag* (bps & IDR) serta *Missed Fill Rate*. Guardrail: *annual slippage drag* wajib < 2% dan *net profit* > 70% *gross profit*.
3. **Disiplin Notifikasi Anti-Overtrading**:
   - Matikan 100% notifikasi harga aplikasi Pintu di HP.
   - Kirim **Windows Toast** + **Telegram Bot** gratis hanya jika ada Action Ticket valid pada jadwal tetap (**21:35 WIB** atau 1×/bulan akhir bulan — melewati 5 menit pertama open bursa AS yang spread-nya lebar).

---

## 8. Struktur Direktori Proyek Baru (`C:\Users\ASUS\Desktop\stock-analyzer\`)

```text
stock-analyzer/
├── MASTER_PLAN.md                 # Dokumen cetak biru ini
├── StockAnalyzer.sln
├── src/
│   ├── StockAnalyzer.Core/        # Pure C# (.NET 10) Zero-Alloc Quant Engine
│   │   ├── Data/                  # AlpacaClient, FredClient, AlphaVantageEarnings, SecEdgarVeto, SqliteStore
│   │   ├── Indicators/            # Span<double> EMA, SMA, ATR, Momentum 1-3-6-12, 12-1, RealizedVol
│   │   ├── Strategies/            # HaaSimpleStrategy, LaaStrategy, QuarterlyStockMomStrategy
│   │   ├── Backtest/              # PortfolioEngine (SoA), PintuCostModel, WfaRunner, CpcvDsrValidator, Bootstrap
│   │   └── Execution/             # ActionTicketGenerator, SlippageTracker, TelegramNotifier
│   └── StockAnalyzer.App/         # WinForms + ScottPlot 5 Desktop UI (Target < 70 MB RAM)
│       ├── Forms/                 # MainForm, DashboardTab, BacktestTab, ActionTicketTab, JournalTab, SettingsForm
│       └── Controls/              # CandlestickChartControl, EquityDrawdownControl, VirtualSignalGrid
└── tests/
    └── StockAnalyzer.Tests/       # xUnit: parity tests, cost model tests, anti-lookahead & split-heal tests
```

---

## 9. Roadmap Implementasi Bertahap

- **Fase 0 — Environment Setup (15 menit, Non-Admin)**: Unduh & ekstrak `.NET 10 LTS SDK (win-x64 ZIP)` ke `C:\Users\ASUS\Tools\dotnet10`, verifikasi `dotnet build`, dan siapkan API key gratis (Alpaca Basic + FRED).
- **Fase 1 — Data Pipeline & SQLite WAL**: Bangun `SqliteStore` (`WITHOUT ROWID`), batch sync Alpaca + FRED, *3-day overlap drift detector*, dan pastikan sync 30–50 aset selesai < 2 detik & 100% offline-ready.
- **Fase 2 — Portfolio Backtest Engine & Pintu Reality Gate**: Implementasikan `PintuCostModel`, `PortfolioEngine` (SoA), strategi **HAA-Simple** + **LAA** + **Quarterly 12-1**, serta validasi WFA + CPCV + DSR + Fee Sensitivity Matrix. *Keputusan Go/No-Go diambil di akhir Fase 2 berdasarkan angka nyata.*
- **Fase 3 — Native WinForms + ScottPlot 5 UI**: Bangun aplikasi desktop ringan (< 70 MB RAM) dengan Candlestick Chart, Equity/Drawdown Curve, Matrix Fee Stress-Test, dan Virtual DataGridView.
- **Fase 4 — Action Ticket, Slippage Tracker & Paper Trial**: Integrasikan generator Action Ticket (format ticker Pintu + Max Limit Price), logger *real fill*, notifikasi Windows Toast + Telegram Bot, lalu jalankan *shadow/paper tracking* sebelum eksekusi modal kecil.

---

## 10. Catatan Kepatuhan & Pengelolaan Risiko (Indonesia)

- **Alternatif Venue**: Untuk strategi *turnover* sangat rendah (HAA-Simple / LAA 2–6× rotasi per tahun), **Pintu Pro Spot (Limit Maker)** sudah sangat layak (~0,46%–0,76% RT). Jika nanti memakai strategi yang lebih aktif atau butuh *Trailing Stop* otomatis tanpa PPh 22 omzet 0,21%, **Pluang US Stocks (Plus)** atau **Gotrade Indonesia (Prestige)** secara struktural lebih efisien.
- **Kepatuhan KYC**: Sesuai POJK 8/2023 & SEOJK 16/2025, transaksi menggunakan KTP orang lain (*nominee*, termasuk orang tua) berisiko pembekuan dana saat *liveness check* dan kerancuan pelaporan pajak SPT/Coretax atas NIK pemilik KTP. Gunakan *paper trading* terlebih dahulu atau pastikan transaksi legal atas nama pemilik akun yang sah dan memahami penuh risikonya.
