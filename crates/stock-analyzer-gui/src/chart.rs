use quant_core::models::DailyBar;
use slint::{Image, Rgb8Pixel, SharedPixelBuffer};

const W: u32 = 680;
const H: u32 = 230;

#[inline]
fn put_px(pixels: &mut [Rgb8Pixel], x: i32, y: i32, c: Rgb8Pixel) {
    if x >= 0 && x < W as i32 && y >= 0 && y < H as i32 {
        pixels[(y as u32 * W + x as u32) as usize] = c;
    }
}

fn fill_rect(pixels: &mut [Rgb8Pixel], x0: i32, y0: i32, x1: i32, y1: i32, c: Rgb8Pixel) {
    let min_x = x0.min(x1).max(0);
    let max_x = x0.max(x1).min(W as i32 - 1);
    let min_y = y0.min(y1).max(0);
    let max_y = y0.max(y1).min(H as i32 - 1);
    for y in min_y..=max_y {
        let row = y as usize * W as usize;
        for x in min_x..=max_x {
            pixels[row + x as usize] = c;
        }
    }
}

fn draw_line(pixels: &mut [Rgb8Pixel], x0: i32, y0: i32, x1: i32, y1: i32, c: Rgb8Pixel) {
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    let mut x = x0;
    let mut y = y0;
    loop {
        put_px(pixels, x, y, c);
        put_px(pixels, x, y + 1, c);
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

fn rolling_sma(bars: &[DailyBar], period: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; bars.len()];
    if period == 0 || bars.is_empty() {
        return out;
    }
    let mut sum = 0.0;
    for i in 0..bars.len() {
        sum += bars[i].close;
        if i >= period {
            sum -= bars[i - period].close;
        }
        if i + 1 >= period {
            out[i] = Some(sum / period as f64);
        }
    }
    out
}

pub fn render_candlestick_chart(bars: &[DailyBar]) -> Image {
    let mut buf = SharedPixelBuffer::<Rgb8Pixel>::new(W, H);
    let pixels = buf.make_mut_slice();

    let bg = Rgb8Pixel { r: 15, g: 19, b: 27 };
    let grid = Rgb8Pixel { r: 30, g: 38, b: 54 };
    let up_c = Rgb8Pixel { r: 34, g: 197, b: 94 };
    let dn_c = Rgb8Pixel { r: 239, g: 68, b: 68 };
    let sma20_c = Rgb8Pixel { r: 234, g: 179, b: 8 };
    let sma50_c = Rgb8Pixel { r: 56, g: 189, b: 248 };
    let sma200_c = Rgb8Pixel { r: 192, g: 132, b: 252 };

    for px in pixels.iter_mut() {
        *px = bg;
    }

    if bars.len() < 5 {
        return Image::from_rgb8(buf);
    }

    let sma20_all = rolling_sma(bars, 20);
    let sma50_all = rolling_sma(bars, 50);
    let sma200_all = rolling_sma(bars, 200);

    let window = bars.len().min(90);
    let start = bars.len() - window;
    let slice = &bars[start..];

    let mut min_p = f64::INFINITY;
    let mut max_p = f64::NEG_INFINITY;
    for i in 0..window {
        let b = slice[i];
        min_p = min_p.min(b.low);
        max_p = max_p.max(b.high);
        if let Some(v) = sma20_all[start + i] {
            min_p = min_p.min(v);
            max_p = max_p.max(v);
        }
        if let Some(v) = sma50_all[start + i] {
            min_p = min_p.min(v);
            max_p = max_p.max(v);
        }
        if let Some(v) = sma200_all[start + i] {
            min_p = min_p.min(v);
            max_p = max_p.max(v);
        }
    }

    if !min_p.is_finite() || !max_p.is_finite() || (max_p - min_p).abs() < 1e-9 {
        return Image::from_rgb8(buf);
    }
    let pad = (max_p - min_p) * 0.06;
    min_p -= pad;
    max_p += pad;

    let pad_l = 12.0;
    let pad_r = 12.0;
    let pad_t = 12.0;
    let pad_b = 12.0;
    let plot_w = W as f64 - pad_l - pad_r;
    let plot_h = H as f64 - pad_t - pad_b;

    let to_y = |price: f64| -> i32 {
        let norm = (price - min_p) / (max_p - min_p);
        (pad_t + (1.0 - norm) * plot_h).round() as i32
    };

    for g in 0..=4 {
        let gy = (pad_t + (g as f64 / 4.0) * plot_h).round() as i32;
        fill_rect(pixels, pad_l as i32, gy, (W as f64 - pad_r) as i32, gy, grid);
    }

    let step = plot_w / window as f64;
    let half_body = ((step * 0.34).floor() as i32).max(1);

    for i in 0..window {
        let b = slice[i];
        let cx = (pad_l + (i as f64 + 0.5) * step).round() as i32;
        let y_h = to_y(b.high);
        let y_l = to_y(b.low);
        let y_o = to_y(b.open);
        let y_c = to_y(b.close);
        let c = if b.close >= b.open { up_c } else { dn_c };

        fill_rect(pixels, cx, y_h, cx, y_l, c);
        let body_top = y_o.min(y_c);
        let body_bot = y_o.max(y_c).max(body_top + 1);
        fill_rect(pixels, cx - half_body, body_top, cx + half_body, body_bot, c);
    }

    let draw_series = |pixels: &mut [Rgb8Pixel], series: &[Option<f64>], color: Rgb8Pixel| {
        let mut prev: Option<(i32, i32)> = None;
        for i in 0..window {
            if let Some(v) = series[start + i] {
                let x = (pad_l + (i as f64 + 0.5) * step).round() as i32;
                let y = to_y(v);
                if let Some((px, py)) = prev {
                    draw_line(pixels, px, py, x, y, color);
                }
                prev = Some((x, y));
            } else {
                prev = None;
            }
        }
    };

    draw_series(pixels, &sma200_all, sma200_c);
    draw_series(pixels, &sma50_all, sma50_c);
    draw_series(pixels, &sma20_all, sma20_c);

    Image::from_rgb8(buf)
}
