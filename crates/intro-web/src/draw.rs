use moonrise_chart::{bounds, decimals, index_at, label, pad, scale, ticks, x_at, Range};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

pub struct Palette {
    pub line: String,
    pub area: String,
    pub grid: String,
    pub text: String,
    pub font: String,
}

const AXIS: f64 = 64.0;

fn ctx(
    canvas: &HtmlCanvasElement,
    w: f64,
    h: f64,
    dpr: f64,
) -> Result<CanvasRenderingContext2d, JsValue> {
    canvas.set_width((w * dpr) as u32);
    canvas.set_height((h * dpr) as u32);
    let c = canvas
        .get_context("2d")?
        .ok_or_else(|| JsValue::from_str("2d"))?
        .dyn_into::<CanvasRenderingContext2d>()
        .map_err(|_| JsValue::from_str("2d"))?;
    c.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0)?;
    c.clear_rect(0.0, 0.0, w, h);
    Ok(c)
}

pub fn prices(h: &std::collections::VecDeque<i64>) -> Vec<f64> {
    h.iter().map(|&v| v as f64 / 100.0).collect()
}

#[allow(clippy::too_many_arguments)]
fn grid(
    c: &CanvasRenderingContext2d,
    r: Range,
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
    p: &Palette,
    min_dec: usize,
) -> Result<(), JsValue> {
    let tk = ticks(r, 4);
    let step = if tk.len() > 1 { tk[1] - tk[0] } else { 1.0 };
    let dec = decimals(step).max(min_dec);
    c.set_font(&p.font);
    c.set_text_baseline("middle");
    c.set_text_align("left");
    c.set_line_width(1.0);
    for &t in &tk {
        let y = scale(t, r, top, bottom).round() + 0.5;
        c.set_stroke_style_str(&p.grid);
        c.begin_path();
        c.move_to(left, y);
        c.line_to(right, y);
        c.stroke();
        c.set_fill_style_str(&p.text);
        c.fill_text(&label(t, dec), right + 8.0, y)?;
    }
    Ok(())
}

fn crosshair(c: &CanvasRenderingContext2d, x: f64, top: f64, bottom: f64, color: &str) {
    let xs = x.round() + 0.5;
    c.set_stroke_style_str(color);
    c.set_line_width(1.0);
    c.begin_path();
    c.move_to(xs, top);
    c.line_to(xs, bottom);
    c.stroke();
}

pub fn sparkline(
    canvas: &HtmlCanvasElement,
    v: &[f64],
    w: f64,
    ht: f64,
    dpr: f64,
    color: &str,
) -> Result<(), JsValue> {
    let c = ctx(canvas, w, ht, dpr)?;
    let Some(r) = bounds(v).map(|r| pad(r, 0.1)) else {
        return Ok(());
    };
    c.set_stroke_style_str(color);
    c.set_line_width(1.5);
    c.set_line_join("round");
    c.begin_path();
    for (i, &p) in v.iter().enumerate() {
        let x = x_at(i, v.len(), 1.0, w - 1.0);
        let y = scale(p, r, 2.0, ht - 2.0);
        if i == 0 {
            c.move_to(x, y);
        } else {
            c.line_to(x, y);
        }
    }
    c.stroke();
    Ok(())
}

pub fn chart(
    canvas: &HtmlCanvasElement,
    v: &[f64],
    w: f64,
    ht: f64,
    dpr: f64,
    hover: f64,
    p: &Palette,
) -> Result<String, JsValue> {
    let c = ctx(canvas, w, ht, dpr)?;
    let Some(r) = bounds(v).map(|r| pad(r, 0.12)) else {
        return Ok(String::new());
    };
    let (left, right, top, bottom) = (0.0, w - AXIS, 8.0, ht - 8.0);
    grid(&c, r, left, right, top, bottom, p, 2)?;
    let pts: Vec<(f64, f64)> = v
        .iter()
        .enumerate()
        .map(|(i, &q)| (x_at(i, v.len(), left, right), scale(q, r, top, bottom)))
        .collect();
    if let (Some(&(x0, _)), Some(&(x1, _))) = (pts.first(), pts.last()) {
        c.begin_path();
        c.move_to(x0, bottom);
        for &(x, y) in &pts {
            c.line_to(x, y);
        }
        c.line_to(x1, bottom);
        c.close_path();
        c.set_fill_style_str(&p.area);
        c.fill();
    }
    c.set_stroke_style_str(&p.line);
    c.set_line_width(2.0);
    c.set_line_join("round");
    c.begin_path();
    for (i, &(x, y)) in pts.iter().enumerate() {
        if i == 0 {
            c.move_to(x, y);
        } else {
            c.line_to(x, y);
        }
    }
    c.stroke();
    if hover < 0.0 || pts.is_empty() {
        return Ok(String::new());
    }
    let i = index_at(hover, pts.len(), left, right);
    let (x, y) = pts[i];
    crosshair(&c, x, top, bottom, &p.text);
    c.set_fill_style_str(&p.line);
    c.begin_path();
    c.arc(x, y, 3.5, 0.0, std::f64::consts::TAU)?;
    c.fill();
    Ok(format!("{i}|{}", label(v[i], 2)))
}

#[allow(clippy::too_many_arguments)]
pub fn bars(
    canvas: &HtmlCanvasElement,
    v: &[f64],
    w: f64,
    ht: f64,
    dpr: f64,
    hover: f64,
    up: &str,
    down: &str,
    p: &Palette,
) -> Result<String, JsValue> {
    let c = ctx(canvas, w, ht, dpr)?;
    let Some(b) = bounds(v) else {
        return Ok(String::new());
    };
    let r = pad(
        Range {
            lo: b.lo.min(0.0),
            hi: b.hi.max(0.0),
        },
        0.1,
    );
    let (left, right, top, bottom) = (0.0, w - AXIS, 8.0, ht - 8.0);
    grid(&c, r, left, right, top, bottom, p, 1)?;
    let zero = scale(0.0, r, top, bottom);
    let slot = (right - left) / v.len() as f64;
    let bw = (slot - 2.0).max(1.0);
    for (i, &q) in v.iter().enumerate() {
        let x = left + slot * i as f64 + (slot - bw) / 2.0;
        let y = scale(q, r, top, bottom);
        c.set_fill_style_str(if q >= 0.0 { up } else { down });
        c.fill_rect(x, y.min(zero), bw, (y - zero).abs().max(1.0));
    }
    if hover < 0.0 {
        return Ok(String::new());
    }
    let i = (((hover - left) / slot).floor().max(0.0) as usize).min(v.len() - 1);
    crosshair(&c, left + slot * (i as f64 + 0.5), top, bottom, &p.text);
    Ok(format!("{i}|{}", label(v[i], 2)))
}

#[allow(clippy::too_many_arguments)]
pub fn candles(
    canvas: &HtmlCanvasElement,
    ohlc: &[f64],
    ema: &[f64],
    marks: &[u32],
    w: f64,
    ht: f64,
    dpr: f64,
    hover: f64,
    up: &str,
    down: &str,
    p: &Palette,
) -> Result<String, JsValue> {
    let c = ctx(canvas, w, ht, dpr)?;
    let n = ohlc.len() / 4;
    if n == 0 {
        return Ok(String::new());
    }
    let Some(r) = bounds(ohlc).map(|r| pad(r, 0.08)) else {
        return Ok(String::new());
    };
    let (left, right, top, bottom) = (0.0, w - AXIS, 12.0, ht - 12.0);
    grid(&c, r, left, right, top, bottom, p, 2)?;
    let slot = (right - left) / n as f64;
    let bw = (slot * 0.6).max(1.0);
    for i in 0..n {
        let (o, h, l, cl) = (
            ohlc[i * 4],
            ohlc[i * 4 + 1],
            ohlc[i * 4 + 2],
            ohlc[i * 4 + 3],
        );
        let cx = left + slot * (i as f64 + 0.5);
        let col = if cl >= o { up } else { down };
        c.set_stroke_style_str(col);
        c.set_fill_style_str(col);
        c.set_line_width(1.0);
        c.begin_path();
        c.move_to(cx.round() + 0.5, scale(h, r, top, bottom));
        c.line_to(cx.round() + 0.5, scale(l, r, top, bottom));
        c.stroke();
        let y0 = scale(o.max(cl), r, top, bottom);
        let y1 = scale(o.min(cl), r, top, bottom);
        c.fill_rect(cx - bw / 2.0, y0, bw, (y1 - y0).max(1.0));
    }
    if ema.len() == n {
        c.set_stroke_style_str(&p.line);
        c.set_line_width(1.5);
        c.begin_path();
        for (i, &e) in ema.iter().enumerate() {
            let x = left + slot * (i as f64 + 0.5);
            let y = scale(e, r, top, bottom);
            if i == 0 {
                c.move_to(x, y);
            } else {
                c.line_to(x, y);
            }
        }
        c.stroke();
    }
    c.set_fill_style_str(&p.line);
    for &m in marks {
        let i = m as usize;
        if i < n {
            let x = left + slot * (i as f64 + 0.5);
            let y = scale(ohlc[i * 4 + 2], r, top, bottom) + 8.0;
            c.begin_path();
            c.move_to(x, y - 4.0);
            c.line_to(x - 4.0, y + 3.0);
            c.line_to(x + 4.0, y + 3.0);
            c.close_path();
            c.fill();
        }
    }
    if hover < 0.0 {
        return Ok(String::new());
    }
    let i = (((hover - left) / slot).floor().max(0.0) as usize).min(n - 1);
    crosshair(&c, left + slot * (i as f64 + 0.5), top, bottom, &p.text);
    Ok(format!(
        "{i}|{}|{}|{}|{}",
        label(ohlc[i * 4], 2),
        label(ohlc[i * 4 + 1], 2),
        label(ohlc[i * 4 + 2], 2),
        label(ohlc[i * 4 + 3], 2)
    ))
}
